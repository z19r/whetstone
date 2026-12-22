use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::{ToolVersions, WhetstoneManifest};
use crate::memory::MemoryProvider;
use crate::{
    config, doctor, headroom, integrations, migrate, preflight, remote, rtk,
    shell, ui, update,
};

pub(crate) const DEFAULT_PROXY: &str = "http://127.0.0.1:8787";

pub fn resolve_assets_dir() -> Result<PathBuf> {
    if let Ok(dir) = std::env::var("WHETSTONE_ASSETS") {
        let p = PathBuf::from(dir);
        if p.is_dir() {
            return Ok(p);
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(bin_dir) = exe.parent() {
            for candidate in ["../assets", "../../assets"] {
                let relative = bin_dir.join(candidate);
                if relative.is_dir() {
                    return Ok(relative.canonicalize()?);
                }
            }
        }
    }

    let home =
        dirs::home_dir().context("could not determine home directory")?;
    let fallback = home.join(".whetstone").join("assets");
    if fallback.is_dir() {
        return Ok(fallback);
    }

    bail!(
        "could not locate whetstone assets — set WHETSTONE_ASSETS or install to ~/.whetstone/assets/"
    );
}

/// `whetstone setup --headroom-remote DEST [--remote-install]`.
#[derive(Debug, Default, Clone)]
pub struct RemoteArg {
    pub dest: Option<String>,
    pub install: bool,
}

pub fn run(
    full: bool,
    headroom_extras: &str,
    remote: &RemoteArg,
) -> Result<()> {
    maybe_self_update(full, headroom_extras, remote);

    let migrated = migrate::detect_and_offer(false)?;

    if ui::is_interactive() {
        return crate::wizard::run(full, headroom_extras, migrated, remote);
    }
    run_sequential(full, headroom_extras, migrated, remote)
}

/// Decide where the Headroom proxy runs, and make a chosen remote ready.
///
/// Returns the value to record as this *project's* `headroom_remote`:
/// `None` leaves the manifest alone (nothing asked, or the choice was saved
/// globally), `Some("")` clears it, `Some("local")` pins this project local
/// under a global remote, and anything else is the ssh destination.
pub(crate) fn configure_headroom_location(
    arg: &RemoteArg,
    headroom_extras: &str,
    full: bool,
) -> Result<Option<String>> {
    let mut global = config::GlobalSettings::load().unwrap_or_default();
    let project = WhetstoneManifest::load(&WhetstoneManifest::path_for(
        &std::env::current_dir()?,
    ))
    .ok()
    .flatten()
    .map(|m| m.settings)
    .unwrap_or_default();
    let current =
        config::ResolvedSettings::resolve(&global, &project).headroom_remote;

    let (dest, for_project, install) = match &arg.dest {
        Some(dest) => (dest.clone(), true, arg.install),
        // `--full` refreshes an existing install; it never re-asks.
        None if full || !ui::is_interactive() => return Ok(None),
        None => {
            let places = ["This machine", "A remote machine (over SSH)"];
            let default = usize::from(current.is_some());
            if ui::select(
                "Where should the Headroom proxy run?",
                &places,
                default,
            ) == 0
            {
                return Ok(local_choice(
                    global.headroom_remote.is_some(),
                    project.headroom_remote.is_some(),
                ));
            }

            let hint = current
                .as_deref()
                .map(|c| format!(" [{c}]"))
                .unwrap_or_default();
            let typed = ui::input(&format!(
                "SSH destination (user@host or an ssh-config alias){hint}:"
            ));
            let dest = if typed.is_empty() {
                current.context("no ssh destination given")?
            } else {
                typed
            };
            remote::validate_dest(&dest)?;

            let scopes = ["This project", "All projects (global default)"];
            let for_project =
                ui::select("Use the remote Headroom for:", &scopes, 0) == 0;
            ensure_reachable(&dest)?;
            let modes =
                ["Install and configure it now", "It is already set up"];
            let install =
                ui::select(&format!("Headroom on {dest}:"), &modes, 0) == 0;
            (dest, for_project, install)
        }
    };

    if arg.dest.is_some() {
        ensure_reachable(&dest)?;
    }
    if install {
        ui::info(&format!("installing headroom on {dest}"));
        remote::install(&dest, headroom_extras)?;
    }
    match remote::status(&dest)?.problem() {
        Some(problem) => ui::warn(&format!(
            "{dest}: {problem} — run `whetstone install-tools` to fix it"
        )),
        None => ui::ok(&format!("remote headroom ready on {dest}")),
    }

    if for_project {
        return Ok(Some(dest));
    }
    global.headroom_remote = Some(dest);
    global.save()?;
    ui::ok("saved remote headroom as the global default");
    // A stale project value would shadow the global one just chosen.
    Ok(project.headroom_remote.map(|_| String::new()))
}

/// What choosing "This machine" records for the project: pin it `local`
/// under a global remote, clear a project remote, else leave things alone.
fn local_choice(global_remote: bool, project_remote: bool) -> Option<String> {
    match (global_remote, project_remote) {
        (true, _) => Some(config::REMOTE_LOCAL.to_string()),
        (false, true) => Some(String::new()),
        (false, false) => None,
    }
}

/// Remote mode needs key/agent login: every launch runs ssh unattended.
fn ensure_reachable(dest: &str) -> Result<()> {
    let Err(e) = remote::reachable(dest) else {
        return Ok(());
    };
    ui::warn(&format!("cannot log in to {dest} without a prompt: {e:#}"));
    if ui::is_interactive()
        && ui::confirm(
            &format!("Run `ssh-copy-id {dest}` to set up key login?"),
            true,
        )
    {
        let _pause = ui::pause_wizard();
        remote::copy_id(dest)?;
        return remote::reachable(dest)
            .context("still cannot log in with a key");
    }
    Err(e).context(
        "a remote headroom needs key-based ssh login (no password prompt)",
    )
}

/// A project-scoped remote has nowhere to live when no manifest is written
/// (memory provider skipped), so it becomes the global default instead.
pub(crate) fn save_remote_globally(project_remote: Option<String>) {
    let Some(dest) = project_remote.filter(|d| !d.is_empty()) else {
        return;
    };
    let mut global = config::GlobalSettings::load().unwrap_or_default();
    global.headroom_remote = Some(dest).filter(|d| d != config::REMOTE_LOCAL);
    match global.save() {
        Ok(()) => ui::warn(
            "no project manifest is written without a memory provider — \
             saved the Headroom location globally instead",
        ),
        Err(e) => ui::warn(&format!("could not save Headroom location: {e:#}")),
    }
}

fn maybe_self_update(
    full: bool,
    headroom_extras: &str,
    remote_arg: &RemoteArg,
) {
    if std::env::var("WHETSTONE_SETUP_UPDATED").is_ok() {
        return;
    }

    let remote = match update::fetch_remote_version() {
        Ok(v) => v,
        Err(_) => return,
    };

    if let Ok(ui::ComponentStatus::Updated(from, to)) =
        update::self_update(&remote)
    {
        ui::ok(&format!(
            "updated whetstone {from} → {to}, restarting setup…"
        ));
        re_exec_setup(full, headroom_extras, remote_arg);
    }
}

fn re_exec_setup(full: bool, headroom_extras: &str, remote: &RemoteArg) -> ! {
    let exe = std::env::current_exe().expect("current exe path");
    let mut cmd = std::process::Command::new(&exe);
    cmd.arg("setup");
    if full {
        cmd.arg("--full");
    }
    cmd.args(["--headroom-extras", headroom_extras]);
    if let Some(dest) = &remote.dest {
        cmd.args(["--headroom-remote", dest]);
        if remote.install {
            cmd.arg("--remote-install");
        }
    }
    cmd.env("WHETSTONE_SETUP_UPDATED", "1");

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let err = cmd.exec();
        ui::fail(&format!("failed to restart setup: {err}"));
    }

    #[cfg(not(unix))]
    {
        match cmd.status() {
            Ok(status) => std::process::exit(status.code().unwrap_or(1)),
            Err(e) => ui::fail(&format!("failed to restart setup: {e}")),
        }
    }
}

fn run_sequential(
    full: bool,
    headroom_extras: &str,
    migrated: bool,
    remote: &RemoteArg,
) -> Result<()> {
    ui::info("whetstone setup");

    let assets = resolve_assets_dir()?;
    ui::ok(&format!("assets at {}", assets.display()));

    ui::info("checking dependencies");
    preflight::check_all()?;

    ui::info("step 1/7 — headroom");
    headroom::install(headroom_extras, full)?;
    let project_remote =
        configure_headroom_location(remote, headroom_extras, full)?;

    ui::info("step 2/7 — rtk");
    rtk::install(full)?;

    ui::info("step 3/7 — shell profile");
    shell::set_anthropic_base_url(DEFAULT_PROXY)?;
    shell::ensure_path_contains_local_bin()?;

    ui::info("step 4/7 — install whetstone binary");
    self_install()?;

    let provider = if migrated {
        ui::info("step 5/7 — memory provider (configured during migration)");
        detect_installed_provider()?
    } else {
        prompt_memory_provider(full)?
    };

    if provider != MemoryProvider::Skip {
        complete_setup(provider, &assets, full, project_remote)?;
    } else {
        save_remote_globally(project_remote);
        ui::info("skipped memory provider, skills, integrations, manifest");
    }

    ui::ok("whetstone setup complete");
    Ok(())
}

/// Shared finishing sequence used by both the headless `setup::run` path and
/// the interactive `wizard::run` path. Assumes binaries (headroom, rtk,
/// whetstone) are already installed.
pub(crate) fn complete_setup(
    provider: MemoryProvider,
    assets: &Path,
    full: bool,
    project_remote: Option<String>,
) -> Result<()> {
    install_general_assets(assets, full)?;
    install_provider_binary(provider)?;
    integrations::run_all(provider)?;
    // Before doctor, so its remote checks see the location just chosen.
    write_manifest(provider, project_remote)?;
    let _report = doctor::run()?;
    generate_stack_setup(provider)?;
    Ok(())
}

pub(crate) fn prompt_memory_provider(full: bool) -> Result<MemoryProvider> {
    let project_dir = std::env::current_dir()?;
    let has_existing = project_dir.join(".claude/whetstone.json").exists()
        || project_dir.join(".claude/commands").is_dir()
        || project_dir.join(".claude/skills").is_dir()
        || project_dir.join(".claude/MEMSTACK.md").exists();

    if full {
        if has_existing {
            ui::info("full update: refreshing existing install");
            return detect_installed_provider();
        }
        ui::info("full update: no existing install found — skipping");
        return Ok(MemoryProvider::Skip);
    }

    let choices = MemoryProvider::CHOICES;
    let idx = ui::select("Choose a memory provider:", &choices, 0);
    Ok(choices[idx])
}

pub(crate) fn detect_installed_provider() -> Result<MemoryProvider> {
    // Prefer the v3 manifest if present.
    let project_dir = std::env::current_dir()?;
    let manifest_path = WhetstoneManifest::path_for(&project_dir);
    if let Some(manifest) = WhetstoneManifest::load(&manifest_path)? {
        return Ok(manifest.provider.into());
    }

    // No manifest yet: default to ICM.
    Ok(MemoryProvider::Icm)
}

pub(crate) fn install_general_assets(assets: &Path, full: bool) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let claude_dir = project_dir.join(".claude");

    copy_subdirs(assets, &claude_dir, full)?;

    Ok(())
}

/// Force-refresh the project's slash commands from bundled assets.
///
/// Used by `whetstone update` (Phase 4.1) when the project's recorded
/// integration-version is behind the binary's bundled
/// [`crate::config::INTEGRATION_VERSION`].
pub(crate) fn refresh_managed_subdirs(assets: &Path) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let claude_dir = project_dir.join(".claude");
    copy_subdirs(assets, &claude_dir, true)
}

/// Force-refresh all bundled project assets.
///
/// Triggered by `whetstone update --full`. v3 only ships slash commands,
/// so this is the same as [`refresh_managed_subdirs`] today.
pub(crate) fn refresh_all_assets(assets: &Path) -> Result<()> {
    refresh_managed_subdirs(assets)
}

/// Expose `icm --version` parsing so callers outside `setup.rs`
/// (e.g. `whetstone update`'s per-project refresh) can update
/// [`crate::config::ToolVersions`] without duplicating the spawn.
pub(crate) fn current_icm_version() -> Option<String> {
    crate::icm::installed_version()
}

/// Install the memory provider's binary only. Integration (init) happens in
/// `integrations::run_all` after this returns.
pub(crate) fn install_provider_binary(provider: MemoryProvider) -> Result<()> {
    match provider {
        MemoryProvider::Icm => crate::icm::install(false),
        MemoryProvider::Skip => Ok(()),
    }
}

/// A fresh manifest that keeps what a rerun of setup must not lose: the
/// project's settings, dismissed models, migration id, and creation time.
fn build_manifest(
    provider: MemoryProvider,
    tools: ToolVersions,
    existing: Option<WhetstoneManifest>,
    project_remote: Option<String>,
) -> WhetstoneManifest {
    let mut manifest = config::WhetstoneManifest::new(provider, tools);
    if let Some(existing) = existing {
        manifest.migration_id = existing.migration_id;
        manifest.settings = existing.settings;
        manifest.dismissed_models = existing.dismissed_models;
        manifest.created_at = existing.created_at;
    }
    if let Some(remote) = project_remote {
        manifest.settings.headroom_remote =
            Some(remote).filter(|r| !r.is_empty());
    }
    manifest
}

fn write_manifest(
    provider: MemoryProvider,
    project_remote: Option<String>,
) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let manifest_path = WhetstoneManifest::path_for(&project_dir);
    let tools = ToolVersions {
        rtk: rtk::installed_version(),
        icm: crate::icm::installed_version(),
        headroom: headroom::installed_version(),
    };
    let existing = WhetstoneManifest::load(&manifest_path).ok().flatten();
    let manifest = build_manifest(provider, tools, existing, project_remote);

    manifest.save(&manifest_path)?;
    ui::ok(&format!("wrote manifest to {}", manifest_path.display()));
    Ok(())
}

/// Copy each bundled skill into `.claude/skills/<name>/`, leaving the
/// user's own skills alone, and drop the pre-skills
/// `.claude/commands/<name>.md` copies older versions wrote.
fn copy_subdirs(assets: &Path, claude_dir: &Path, force: bool) -> Result<()> {
    let src = assets.join("skills");
    if !src.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(&src)? {
        let entry = entry?;
        if !entry.path().is_dir() {
            continue;
        }
        let name = entry.file_name();
        let dest = claude_dir.join("skills").join(&name);
        if force || !dest.is_dir() {
            copy_dir_recursive(&entry.path(), &dest)?;
        }
        let mut legacy = name.clone();
        legacy.push(".md");
        let _ = fs::remove_file(claude_dir.join("commands").join(legacy));
    }
    // Only succeeds when the user has no commands of their own left.
    let _ = fs::remove_dir(claude_dir.join("commands"));
    Ok(())
}

pub(crate) fn generate_stack_setup(provider: MemoryProvider) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let dest = project_dir.join("STACK-SETUP.md");
    let content = stack_setup_content(provider);
    fs::write(&dest, content)?;
    ui::ok("generated STACK-SETUP.md");
    Ok(())
}

fn copy_dir_recursive(src: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dest_path = dest.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dest_path)?;
        } else {
            fs::copy(&src_path, &dest_path)?;
        }
    }
    Ok(())
}

fn stack_setup_content(provider: MemoryProvider) -> String {
    let provider_row = match provider {
        MemoryProvider::Icm => {
            "| ICM | Embedded SQLite memory, zero dependencies | persistent context |"
        }
        MemoryProvider::Skip => "| — | No memory provider installed | — |",
    };

    format!(
        r#"# Whetstone (Claude Code stack)

This project was set up with Whetstone: Headroom, RTK, and {provider} for
token-efficient Claude Code sessions.

## Quick Start

```bash
whetstone              # Start Claude with Headroom proxy
whetstone claude       # Same as above
whetstone doctor       # Inspect ~/.claude/settings.json
```

## Tools

| Tool | Purpose | Savings |
|------|---------|---------|
| Headroom | HTTP proxy compresses context before API | 50-90% |
| RTK | Hook rewrites CLI output before entering context | 60-90% |
{provider_row}

## Configuration

| File | Purpose |
|------|---------|
| `~/.claude/settings.json` | Hook registrations (written by rtk init / icm init) |
| `.claude/whetstone.json` | Project manifest (whetstone, integration, tool versions) |

## Uninstall

Per-project: `whetstone uninstall`
"#,
        provider = provider.name(),
        provider_row = provider_row,
    )
}

pub(crate) fn self_install() -> Result<()> {
    let current_exe = std::env::current_exe()
        .context("could not determine current executable path")?;

    let home =
        dirs::home_dir().context("could not determine home directory")?;
    let bin_dir = home.join(".local").join("bin");
    fs::create_dir_all(&bin_dir)?;

    let dest = bin_dir.join("whetstone");

    if dest.exists() && same_file(&current_exe, &dest) {
        ui::ok("whetstone binary already in place");
        return Ok(());
    }

    if dest.exists() || dest.symlink_metadata().is_ok() {
        fs::remove_file(&dest)
            .with_context(|| format!("removing old {}", dest.display()))?;
    }

    install_link_or_copy(&current_exe, &dest)?;

    Ok(())
}

#[cfg(unix)]
fn install_link_or_copy(
    src: &std::path::Path,
    dest: &std::path::Path,
) -> Result<()> {
    std::os::unix::fs::symlink(src, dest).with_context(|| {
        format!("symlinking {} → {}", dest.display(), src.display())
    })?;
    ui::ok(&format!("symlinked to {}", dest.display()));
    Ok(())
}

#[cfg(not(unix))]
fn install_link_or_copy(
    src: &std::path::Path,
    dest: &std::path::Path,
) -> Result<()> {
    fs::copy(src, dest)
        .with_context(|| format!("copying binary to {}", dest.display()))?;
    ui::ok(&format!("installed to {}", dest.display()));
    Ok(())
}

fn same_file(a: &PathBuf, b: &PathBuf) -> bool {
    let Ok(a_canon) = fs::canonicalize(a) else {
        return false;
    };
    let Ok(b_canon) = fs::canonicalize(b) else {
        return false;
    };
    a_canon == b_canon
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rerunning_setup_keeps_project_settings() {
        let mut existing = WhetstoneManifest::new(
            MemoryProvider::Icm,
            ToolVersions::default(),
        );
        existing.settings.api_model = Some("claude-opus-5-5".into());
        existing.settings.headroom_remote = Some("me@box".into());
        existing.dismissed_models.push("claude-opus-5".into());
        existing.set_migration_id("20260607-153012");
        let created = existing.created_at;

        let rebuilt = build_manifest(
            MemoryProvider::Icm,
            ToolVersions::default(),
            Some(existing),
            None,
        );

        assert_eq!(
            rebuilt.settings.api_model.as_deref(),
            Some("claude-opus-5-5")
        );
        assert_eq!(rebuilt.settings.headroom_remote.as_deref(), Some("me@box"));
        assert_eq!(rebuilt.dismissed_models, vec!["claude-opus-5".to_string()]);
        assert_eq!(rebuilt.migration_id(), Some("20260607-153012"));
        assert_eq!(rebuilt.created_at, created);
    }

    #[test]
    fn choosing_this_machine_overrides_clears_or_does_nothing() {
        assert_eq!(local_choice(true, false).as_deref(), Some("local"));
        assert_eq!(local_choice(true, true).as_deref(), Some("local"));
        assert_eq!(local_choice(false, true).as_deref(), Some(""));
        assert_eq!(local_choice(false, false), None);
    }

    #[test]
    fn chosen_location_is_set_overridden_or_cleared() {
        let build = |existing: Option<&str>, chosen: Option<&str>| {
            let mut m = WhetstoneManifest::new(
                MemoryProvider::Icm,
                ToolVersions::default(),
            );
            m.settings.headroom_remote = existing.map(str::to_string);
            build_manifest(
                MemoryProvider::Icm,
                ToolVersions::default(),
                Some(m),
                chosen.map(str::to_string),
            )
            .settings
            .headroom_remote
        };
        assert_eq!(build(None, Some("me@box")).as_deref(), Some("me@box"));
        assert_eq!(build(Some("old"), Some("local")).as_deref(), Some("local"));
        assert_eq!(build(Some("old"), Some("")), None);
        assert_eq!(build(Some("old"), None).as_deref(), Some("old"));
    }
    #[test]
    fn skills_install_beside_user_files_and_replace_legacy_commands() {
        let assets = tempfile::tempdir().unwrap();
        let skill = assets.path().join("skills/whetstone-status");
        fs::create_dir_all(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "new").unwrap();

        let claude = tempfile::tempdir().unwrap();
        let c = claude.path();
        fs::create_dir_all(c.join("skills/mine")).unwrap();
        fs::create_dir_all(c.join("commands")).unwrap();
        fs::write(c.join("commands/whetstone-status.md"), "old").unwrap();

        copy_subdirs(assets.path(), c, false).unwrap();

        let got = c.join("skills/whetstone-status/SKILL.md");
        assert_eq!(fs::read_to_string(got).unwrap(), "new");
        assert!(c.join("skills/mine").is_dir());
        assert!(!c.join("commands").exists());

        fs::create_dir_all(c.join("commands")).unwrap();
        fs::write(c.join("commands/user.md"), "keep").unwrap();
        copy_subdirs(assets.path(), c, true).unwrap();
        assert!(c.join("commands/user.md").is_file());
    }
}
