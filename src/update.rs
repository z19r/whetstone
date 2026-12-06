use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::{ToolVersions, WhetstoneManifest, INTEGRATION_VERSION};
use crate::memory::MemoryProvider;
use crate::{
    claude_code, doctor, headroom, icm, integrations, migrate, rtk, setup, ui,
    version,
};

const REMOTE_VERSION_URL: &str =
    "https://raw.githubusercontent.com/z19r/whetstone/main/VERSION";
const RELEASE_URL_BASE: &str =
    "https://github.com/z19r/whetstone/releases/download";
const CACHE_TTL_SECS: u64 = 12 * 60 * 60;

#[derive(Debug, Serialize, Deserialize)]
struct VersionCache {
    whetstone_latest: String,
    #[serde(default)]
    rtk_latest: Option<String>,
    #[serde(default)]
    rtk_current: Option<String>,
    #[serde(default)]
    headroom_latest: Option<String>,
    #[serde(default)]
    headroom_current: Option<String>,
    #[serde(default)]
    claude_code_latest: Option<String>,
    #[serde(default)]
    claude_code_current: Option<String>,
    #[serde(default)]
    icm_latest: Option<String>,
    #[serde(default)]
    icm_current: Option<String>,
    /// Phase 4.3: bundled `INTEGRATION_VERSION` at last cache write.
    /// `#[serde(default)]` so v1-format caches still parse.
    #[serde(default)]
    integration_version_bundled: Option<u32>,
    /// Phase 4.3: project `whetstone.json` integration_version at last
    /// `whetstone update` run from this cwd.
    #[serde(default)]
    integration_version_project: Option<u32>,
    timestamp: u64,
}

pub struct OutdatedComponent {
    pub name: &'static str,
    pub current: String,
    pub latest: String,
}

fn cache_path() -> Result<PathBuf> {
    let home =
        dirs::home_dir().context("could not determine home directory")?;
    let dir = home.join(".cache").join("whetstone");
    fs::create_dir_all(&dir)?;
    Ok(dir.join("update-check"))
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn read_cache() -> Option<VersionCache> {
    let path = cache_path().ok()?;
    let content = fs::read_to_string(&path).ok()?;

    if let Ok(cache) = serde_json::from_str::<VersionCache>(&content) {
        return Some(cache);
    }

    let mut lines = content.lines();
    let ver = lines.next()?.trim().to_string();
    let ts: u64 = lines.next()?.trim().parse().ok()?;
    Some(VersionCache {
        whetstone_latest: ver,
        rtk_latest: None,
        rtk_current: None,
        headroom_latest: None,
        headroom_current: None,
        claude_code_latest: None,
        claude_code_current: None,
        icm_latest: None,
        icm_current: None,
        integration_version_bundled: None,
        integration_version_project: None,
        timestamp: ts,
    })
}

fn write_cache(cache: &VersionCache) {
    if let Ok(path) = cache_path() {
        if let Ok(json) = serde_json::to_string(cache) {
            let _ = fs::write(path, json);
        }
    }
}

pub(crate) fn fetch_remote_version() -> Result<String> {
    let body = ureq::get(REMOTE_VERSION_URL)
        .call()
        .context("fetching remote VERSION")?
        .into_body()
        .read_to_string()
        .context("reading remote VERSION body")?;

    version::extract_semver(body.trim())
        .context("no valid semver in remote VERSION")
}

/// Seconds since the version cache was last written; `None` when absent.
pub fn cache_age_secs() -> Option<u64> {
    read_cache().map(|c| now_epoch().saturating_sub(c.timestamp))
}

/// Query every component's latest version and rewrite the cache without
/// installing anything. Keeps the integration-version fields only
/// `whetstone update` knows how to compute. Silent: runs in the background
/// watcher, so a network failure just leaves the old cache in place.
pub fn refresh_cache() {
    let Ok(whetstone_latest) = fetch_remote_version() else {
        return;
    };
    let prev = read_cache();
    write_cache(&VersionCache {
        whetstone_latest,
        rtk_current: rtk::installed_version(),
        rtk_latest: rtk::latest_remote_version(),
        headroom_current: headroom::installed_version(),
        headroom_latest: headroom::latest_remote_version(),
        claude_code_current: claude_code::installed_version(),
        claude_code_latest: claude_code::latest_npm_version(),
        icm_current: icm::installed_version(),
        icm_latest: icm::latest_remote_version(),
        integration_version_bundled: prev
            .as_ref()
            .and_then(|c| c.integration_version_bundled),
        integration_version_project: prev
            .as_ref()
            .and_then(|c| c.integration_version_project),
        timestamp: now_epoch(),
    });
}

pub fn check_cached_upgrade() -> Vec<OutdatedComponent> {
    let mut outdated = Vec::new();

    let Some(cache) = read_cache() else {
        return outdated;
    };
    if now_epoch().saturating_sub(cache.timestamp) > CACHE_TTL_SECS {
        return outdated;
    }

    let current_whetstone = version::current().to_string();
    if version::is_older(&current_whetstone, &cache.whetstone_latest) {
        outdated.push(OutdatedComponent {
            name: "whetstone",
            current: current_whetstone,
            latest: cache.whetstone_latest.clone(),
        });
    }

    if let (Some(current), Some(latest)) =
        (&cache.rtk_current, &cache.rtk_latest)
    {
        if version::is_older(current, latest) {
            outdated.push(OutdatedComponent {
                name: "rtk",
                current: current.clone(),
                latest: latest.clone(),
            });
        }
    }

    if let (Some(current), Some(latest)) =
        (&cache.headroom_current, &cache.headroom_latest)
    {
        if version::is_older(current, latest) {
            outdated.push(OutdatedComponent {
                name: "headroom",
                current: current.clone(),
                latest: latest.clone(),
            });
        }
    }

    if let (Some(current), Some(latest)) =
        (&cache.claude_code_current, &cache.claude_code_latest)
    {
        if version::is_older(current, latest) {
            outdated.push(OutdatedComponent {
                name: "claude code",
                current: current.clone(),
                latest: latest.clone(),
            });
        }
    }

    if let (Some(current), Some(latest)) =
        (&cache.icm_current, &cache.icm_latest)
    {
        if version::is_older(current, latest) {
            outdated.push(OutdatedComponent {
                name: "memory (ICM)",
                current: current.clone(),
                latest: latest.clone(),
            });
        }
    }

    outdated
}

fn detect_target() -> Option<&'static str> {
    let arch = std::env::consts::ARCH;
    let os = std::env::consts::OS;

    match (os, arch) {
        ("linux", "x86_64") => Some("x86_64-unknown-linux-gnu"),
        ("linux", "aarch64") => Some("aarch64-unknown-linux-gnu"),
        ("macos", "x86_64") => Some("x86_64-apple-darwin"),
        ("macos", "aarch64") => Some("aarch64-apple-darwin"),
        _ => None,
    }
}

pub(crate) fn self_update(latest: &str) -> Result<ui::ComponentStatus> {
    let current = version::current().to_string();

    if !version::is_older(&current, latest) {
        return Ok(ui::ComponentStatus::UpToDate(current));
    }

    let target =
        detect_target().context("unsupported platform for self-update")?;
    let url = format!("{RELEASE_URL_BASE}/v{latest}/whetstone-{target}.tar.gz");

    let mut sp = ui::spinner(&format!("downloading whetstone {latest}"));

    let resp = ureq::get(&url)
        .call()
        .with_context(|| format!("downloading {url}"))?;

    let mut compressed = Vec::new();
    resp.into_body()
        .into_reader()
        .read_to_end(&mut compressed)
        .context("reading release tarball")?;

    sp.finish_and_clear();

    let decoder = flate2::read::GzDecoder::new(compressed.as_slice());
    let mut archive = tar::Archive::new(decoder);

    let current_exe =
        std::env::current_exe().context("locating current binary")?;
    let parent = current_exe
        .parent()
        .context("no parent dir for current binary")?;
    let staging = parent.join(".whetstone-update");

    for entry in archive.entries().context("reading tar entries")? {
        let mut entry = entry.context("reading tar entry")?;
        let path = entry.path().context("reading entry path")?;
        if path.file_name().and_then(|n| n.to_str()) == Some("whetstone") {
            entry
                .unpack(&staging)
                .context("extracting whetstone binary")?;
            break;
        }
    }

    if !staging.exists() {
        bail!("whetstone binary not found in release tarball");
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(e) =
            fs::set_permissions(&staging, fs::Permissions::from_mode(0o755))
        {
            let _ = fs::remove_file(&staging);
            return Err(e).context("setting permissions on new binary");
        }
    }

    let mut backup_name = current_exe
        .file_name()
        .context("no file name on current_exe")?
        .to_os_string();
    backup_name.push(".old");
    let backup = current_exe.with_file_name(backup_name);

    if let Err(e) = fs::rename(&current_exe, &backup) {
        let _ = fs::remove_file(&staging);
        return Err(e).context("backing up current binary");
    }

    if let Err(e) = fs::rename(&staging, &current_exe) {
        let _ = fs::rename(&backup, &current_exe);
        let _ = fs::remove_file(&staging);
        return Err(e).context("replacing binary with new version");
    }

    let _ = fs::remove_file(&backup);

    Ok(ui::ComponentStatus::Updated(current, latest.to_string()))
}

/// Warn when an upgrade was attempted but the version didn't change and the
/// remote claims a newer release exists.
fn warn_if_upgrade_stuck(
    name: &str,
    status: &ui::ComponentStatus,
    remote: Option<&str>,
) {
    if let ui::ComponentStatus::UpToDate(installed) = status {
        if let Some(latest) = remote {
            if version::is_older(installed, latest) {
                ui::warn(&format!(
                    "{name} {installed} — upgrade to {latest} was attempted but did not install"
                ));
            }
        }
    }
}

/// Decision for a single managed dependency (rtk / headroom / claude code).
///
/// Pure function so we can pin the `full` semantics in a unit test without
/// touching the network or shelling out.
#[derive(Debug, PartialEq, Eq)]
enum DependencyDecision {
    UpToDate(String),
    Refresh,
    NotInstalled,
}

/// Bring the remote host's headroom up to the latest release, like the local
/// one above it.
fn update_remote_headroom(
    dest: &str,
    latest: Option<&str>,
    full: bool,
) -> ui::ComponentStatus {
    use ui::ComponentStatus as S;
    let current = match crate::remote::status(dest) {
        Ok(status) => status.headroom,
        Err(e) => return S::Failed(format!("{e:#}")),
    };
    match dependency_decision(current.as_deref(), latest, full) {
        DependencyDecision::UpToDate(v) => S::UpToDate(v),
        DependencyDecision::NotInstalled => S::NotInstalled,
        DependencyDecision::Refresh => {
            let extras = headroom::upgrade_extras(headroom::recorded_extras());
            if let Err(e) = crate::remote::install(dest, &extras) {
                return S::Failed(format!("{e:#}"));
            }
            let new = crate::remote::status(dest).ok().and_then(|s| s.headroom);
            match (current, new) {
                (Some(old), Some(new)) if old != new => S::Updated(old, new),
                (_, Some(new)) => S::UpToDate(new),
                _ => S::Failed("not runnable after upgrade".into()),
            }
        }
    }
}

fn dependency_decision(
    installed: Option<&str>,
    remote_latest: Option<&str>,
    full: bool,
) -> DependencyDecision {
    match (installed, remote_latest) {
        (None, _) => DependencyDecision::NotInstalled,
        (Some(cur), Some(latest))
            if !version::is_older(cur, latest) && !full =>
        {
            DependencyDecision::UpToDate(cur.to_string())
        }
        (Some(_), _) => DependencyDecision::Refresh,
    }
}

/// Phase 4.1 decision: should we re-apply per-project integration assets
/// because the bundled integration-version is ahead of what the project
/// recorded — or because the user passed `--full`?
///
/// Pure function so the version-diff/refresh policy can be pinned in unit
/// tests without touching the filesystem, network, or shelling out.
#[derive(Debug, PartialEq, Eq)]
enum ProjectRefreshDecision {
    /// No `.claude/whetstone.json` in cwd — this isn't a v3 project, so
    /// `whetstone update` has no project to refresh.
    NoManifest,
    /// Project is at-or-ahead of the bundled integration version and the
    /// user didn't ask for `--full`.
    UpToDate(u32),
    /// Re-run integrations + refresh slash commands and rules.
    Refresh {
        from: u32,
        to: u32,
        /// `true` when `--full` is what triggered the refresh (i.e. the
        /// versions match but the user asked for it anyway).
        forced: bool,
    },
}

fn project_refresh_decision(
    project_integration_version: Option<u32>,
    bundled_integration_version: u32,
    full: bool,
) -> ProjectRefreshDecision {
    match project_integration_version {
        None => ProjectRefreshDecision::NoManifest,
        Some(current) if current >= bundled_integration_version && !full => {
            ProjectRefreshDecision::UpToDate(current)
        }
        Some(current) => ProjectRefreshDecision::Refresh {
            from: current,
            to: bundled_integration_version,
            forced: full && current >= bundled_integration_version,
        },
    }
}

/// Phase 4.1 + 4.2: re-apply per-project integration assets and re-run
/// each tool's own `init` when the bundled integration-version has moved
/// (or `--full` forces it). Returns the project's recorded
/// integration_version *after* this call, for caching.
///
/// `current_project_version` is returned even when no work happens so the
/// caller can stash it in the [`VersionCache`].
fn refresh_project_integration(full: bool) -> Result<Option<u32>> {
    let Ok(project_dir) = std::env::current_dir() else {
        return Ok(None);
    };
    let manifest_path = WhetstoneManifest::path_for(&project_dir);

    let mut manifest = match WhetstoneManifest::load(&manifest_path)
        .with_context(|| format!("loading {}", manifest_path.display()))?
    {
        Some(m) => m,
        None => {
            // Not a v3 project — nothing to refresh. The startup hand-off
            // in `migrate::detect_and_offer` already covered the v2 case.
            return Ok(None);
        }
    };

    let decision = project_refresh_decision(
        Some(manifest.integration_version),
        INTEGRATION_VERSION,
        full,
    );

    let (from, to, forced) = match decision {
        ProjectRefreshDecision::NoManifest => return Ok(None),
        ProjectRefreshDecision::UpToDate(v) => {
            ui::info(&format!(
                "project integration v{v} matches bundled v{INTEGRATION_VERSION} — no refresh needed"
            ));
            return Ok(Some(v));
        }
        ProjectRefreshDecision::Refresh { from, to, forced } => {
            (from, to, forced)
        }
    };

    if forced {
        ui::info(&format!(
            "full mode — re-applying project integration at v{to} (was v{from})"
        ));
    } else {
        ui::info(&format!(
            "project integration v{from} is behind bundled v{to} — refreshing"
        ));
    }

    let assets = setup::resolve_assets_dir()
        .context("locating bundled whetstone assets")?;

    if full {
        setup::refresh_all_assets(&assets)
            .context("refreshing project assets (skills + commands + rules)")?;
    } else {
        setup::refresh_managed_subdirs(&assets)
            .context("refreshing project slash commands and rules")?;
    }

    let provider: MemoryProvider = manifest.provider.clone().into();
    integrations::run_all(provider)
        .context("re-running tool inits (`rtk init` / `icm init`)")?;

    // Phase 4.2: best-effort. Failures are logged but don't fail update.
    match headroom::learn() {
        Ok(true) => {
            ui::ok("headroom learn refreshed CLAUDE.md learned patterns")
        }
        Ok(false) => {} // headroom missing or no `learn` subcommand
        Err(e) => ui::warn(&format!("headroom learn skipped: {e:#}")),
    }

    let _report =
        doctor::run().context("running `whetstone doctor` after refresh")?;

    manifest.integration_version = INTEGRATION_VERSION;
    manifest.tool_versions = ToolVersions {
        rtk: rtk::installed_version(),
        icm: setup::current_icm_version(),
        headroom: headroom::installed_version(),
    };
    manifest
        .touch_and_save(&manifest_path)
        .with_context(|| format!("updating {}", manifest_path.display()))?;

    ui::ok(&format!("project integration refreshed to v{to}"));
    Ok(Some(manifest.integration_version))
}

/// Whetstone self-update + dependency refresh.
///
/// `full` plumbs the user's `--full` flag through. Today (Phase 2.4) it:
///   - logs an explicit "full mode" banner, and
///   - forces a refresh of `rtk` / `headroom` even when their installed
///     version already satisfies the remote latest. Without `full`, an
///     up-to-date component is left alone.
///
/// Phase 4.1 then re-runs per-project integration (asset refresh +
/// tool inits + doctor + manifest bump) whenever the bundled
/// `INTEGRATION_VERSION` is ahead of the project, or `--full` is set.
pub fn run(full: bool) -> Result<()> {
    ui::section("whetstone update");

    // Phase 3.8: detect v2 markers and offer migration before pulling new
    // versions of v3 tools — migration is a precondition for v3 update.
    if migrate::detect_and_offer(false)? {
        return Ok(());
    }

    if full {
        ui::info(
            "full mode — forcing refresh of dependencies and project assets",
        );
    }

    let mut sp = ui::spinner("checking for updates");
    let whetstone_latest = fetch_remote_version()?;
    let rtk_remote = rtk::latest_remote_version();
    let headroom_remote = headroom::latest_remote_version();
    let claude_code_remote = claude_code::latest_npm_version();
    sp.finish_and_clear();

    let current = version::current().to_string();
    let rtk_current = rtk::installed_version();
    let headroom_current = headroom::installed_version();
    let claude_code_current = claude_code::installed_version();
    let mut updated_count = 0u32;

    let whetstone_status = match self_update(&whetstone_latest) {
        Ok(status) => status,
        Err(e) => ui::ComponentStatus::Failed(format!("{e:#}")),
    };
    if matches!(&whetstone_status, ui::ComponentStatus::Updated(_, _)) {
        updated_count += 1;
    }
    ui::component_line("whetstone", &whetstone_status);

    let rtk_status = match dependency_decision(
        rtk_current.as_deref(),
        rtk_remote.as_deref(),
        full,
    ) {
        DependencyDecision::UpToDate(v) => ui::ComponentStatus::UpToDate(v),
        DependencyDecision::Refresh => match rtk::update() {
            Ok(status) => {
                warn_if_upgrade_stuck("rtk", &status, rtk_remote.as_deref());
                status
            }
            Err(e) => ui::ComponentStatus::Failed(format!("{e:#}")),
        },
        DependencyDecision::NotInstalled => ui::ComponentStatus::NotInstalled,
    };
    if matches!(&rtk_status, ui::ComponentStatus::Updated(_, _)) {
        updated_count += 1;
    }
    ui::component_line("rtk", &rtk_status);

    let headroom_status = match dependency_decision(
        headroom_current.as_deref(),
        headroom_remote.as_deref(),
        full,
    ) {
        DependencyDecision::UpToDate(v) => ui::ComponentStatus::UpToDate(v),
        DependencyDecision::Refresh => match headroom::update() {
            Ok(status) => {
                warn_if_upgrade_stuck(
                    "headroom",
                    &status,
                    headroom_remote.as_deref(),
                );
                status
            }
            Err(e) => ui::ComponentStatus::Failed(format!("{e:#}")),
        },
        DependencyDecision::NotInstalled => ui::ComponentStatus::NotInstalled,
    };
    if matches!(&headroom_status, ui::ComponentStatus::Updated(_, _)) {
        updated_count += 1;
    }
    ui::component_line("headroom", &headroom_status);

    if let Some(dest) = crate::remote::configured() {
        let status =
            update_remote_headroom(&dest, headroom_remote.as_deref(), full);
        if matches!(&status, ui::ComponentStatus::Updated(_, _)) {
            updated_count += 1;
            // Deliberately not restarted: a live session may be mid-request
            // on a proxy there, same reason local proxies are left alone.
            ui::info(&format!(
                "proxies already running on {dest} keep the old version \
                 until they stop (`whetstone install-tools --force` restarts them)"
            ));
        }
        ui::component_line(&format!("headroom @ {dest}"), &status);
    }

    // A headroom upgrade can shift its binary path, leaving the registered MCP
    // command stale and making `headroom_retrieve` warn every session start.
    // Re-sync the registration (only if the user already had it installed).
    if matches!(&headroom_status, ui::ComponentStatus::Updated(_, _)) {
        match headroom::resync_mcp_if_registered() {
            Ok(true) => ui::ok("re-synced headroom MCP registration"),
            Ok(false) => {}
            Err(e) => ui::warn(&format!("headroom MCP re-sync skipped: {e:#}")),
        }
    }

    let claude_code_status = match dependency_decision(
        claude_code_current.as_deref(),
        claude_code_remote.as_deref(),
        full,
    ) {
        DependencyDecision::UpToDate(v) => ui::ComponentStatus::UpToDate(v),
        DependencyDecision::Refresh => {
            let cur = claude_code_current.as_deref().unwrap_or("?");
            let latest = claude_code_remote.as_deref().unwrap_or("?");
            if ui::confirm(
                &format!("Claude Code update available ({cur} → {latest}). Update now?"),
                true,
            ) {
                match claude_code::update(claude_code_remote.as_deref()) {
                    Ok(status) => {
                        if matches!(&status, ui::ComponentStatus::Updated(_, _)) {
                            updated_count += 1;
                        }
                        status
                    }
                    Err(e) => ui::ComponentStatus::Failed(format!("{e:#}")),
                }
            } else {
                ui::ComponentStatus::UpToDate(cur.to_string())
            }
        }
        DependencyDecision::NotInstalled => ui::ComponentStatus::NotInstalled,
    };
    ui::component_line("claude code", &claude_code_status);

    let icm_current = icm::installed_version();
    let icm_remote = icm::latest_remote_version();
    let memory_status = match dependency_decision(
        icm_current.as_deref(),
        icm_remote.as_deref(),
        full,
    ) {
        DependencyDecision::UpToDate(v) => ui::ComponentStatus::UpToDate(v),
        DependencyDecision::Refresh => match icm::update() {
            Ok(status) => {
                warn_if_upgrade_stuck("icm", &status, icm_remote.as_deref());
                status
            }
            Err(e) => ui::ComponentStatus::Failed(format!("{e:#}")),
        },
        DependencyDecision::NotInstalled => ui::ComponentStatus::NotInstalled,
    };
    if matches!(&memory_status, ui::ComponentStatus::Updated(_, _)) {
        updated_count += 1;
    }
    ui::component_line("memory (ICM)", &memory_status);

    // Phase 4.1: per-project integration refresh. Logs and never aborts
    // the parent `update` call — we still want to write the cache below.
    let project_integration_version = match refresh_project_integration(full) {
        Ok(v) => v,
        Err(e) => {
            ui::warn(&format!("project integration refresh failed: {e:#}"));
            None
        }
    };

    // Use post-update installed versions as effective latest for the cache.
    // If an upgrade was attempted but didn't change the version (e.g.,
    // Python constraints prevent the PyPI latest from installing), this
    // prevents the startup banner from nagging about an unreachable version.
    write_cache(&VersionCache {
        whetstone_latest: whetstone_latest.clone(),
        rtk_current: rtk::installed_version(),
        rtk_latest: rtk::installed_version().or(rtk_remote),
        headroom_current: headroom::installed_version(),
        headroom_latest: headroom::installed_version().or(headroom_remote),
        claude_code_current: claude_code::installed_version(),
        claude_code_latest: claude_code::installed_version()
            .or(claude_code_remote),
        icm_current: icm::installed_version(),
        icm_latest: icm::installed_version().or(icm_remote),
        integration_version_bundled: Some(INTEGRATION_VERSION),
        integration_version_project: project_integration_version,
        timestamp: now_epoch(),
    });

    // A component that vanished between runs is not an update problem —
    // point at the command that puts it back rather than silently printing
    // "not installed" forever.
    let missing: Vec<&str> = [
        ("rtk", &rtk_status),
        ("headroom", &headroom_status),
        ("claude code", &claude_code_status),
        ("memory (ICM)", &memory_status),
    ]
    .into_iter()
    .filter(|(_, status)| matches!(status, ui::ComponentStatus::NotInstalled))
    .map(|(name, _)| name)
    .collect();

    if !missing.is_empty() {
        ui::warn(&format!(
            "{} not installed — run `whetstone install-tools` to reinstall",
            missing.join(", "),
        ));
    }

    if updated_count > 0 {
        ui::summary_ok(&format!("Updated {updated_count} component(s)"));
        if matches!(&whetstone_status, ui::ComponentStatus::Updated(_, _)) {
            ui::info(&format!(
                "whetstone updated from {current} → {whetstone_latest} — \
                 restart your shell to use it"
            ));
        }
    } else {
        let has_failures =
            matches!(&whetstone_status, ui::ComponentStatus::Failed(_))
                || matches!(&rtk_status, ui::ComponentStatus::Failed(_))
                || matches!(&headroom_status, ui::ComponentStatus::Failed(_))
                || matches!(
                    &claude_code_status,
                    ui::ComponentStatus::Failed(_)
                )
                || matches!(&memory_status, ui::ComponentStatus::Failed(_));

        if has_failures {
            ui::summary_info(
                "Some components failed to update — see errors above",
            );
        } else {
            ui::summary_ok("Everything is up to date");
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_flag_forces_refresh_even_when_up_to_date() {
        // Phase 2.4 regression: previously `_full` was ignored. The user's
        // explicit `--full` must override "installed is already latest".
        assert_eq!(
            dependency_decision(Some("0.42.3"), Some("0.42.3"), true),
            DependencyDecision::Refresh,
        );
    }

    #[test]
    fn no_full_flag_skips_when_up_to_date() {
        assert_eq!(
            dependency_decision(Some("0.42.3"), Some("0.42.3"), false),
            DependencyDecision::UpToDate("0.42.3".into()),
        );
    }

    #[test]
    fn refresh_when_installed_is_older() {
        assert_eq!(
            dependency_decision(Some("0.41.0"), Some("0.42.3"), false),
            DependencyDecision::Refresh,
        );
    }

    #[test]
    fn not_installed_short_circuits_regardless_of_full_flag() {
        assert_eq!(
            dependency_decision(None, Some("0.42.3"), true),
            DependencyDecision::NotInstalled,
        );
        assert_eq!(
            dependency_decision(None, None, false),
            DependencyDecision::NotInstalled,
        );
    }

    // ---- Phase 4.1: project_refresh_decision ----

    #[test]
    fn no_manifest_means_nothing_to_refresh() {
        assert_eq!(
            project_refresh_decision(None, INTEGRATION_VERSION, false),
            ProjectRefreshDecision::NoManifest,
        );
        // `--full` cannot conjure a v3 manifest from thin air.
        assert_eq!(
            project_refresh_decision(None, INTEGRATION_VERSION, true),
            ProjectRefreshDecision::NoManifest,
        );
    }

    #[test]
    fn at_version_skips_when_not_full() {
        assert_eq!(
            project_refresh_decision(Some(1), 1, false),
            ProjectRefreshDecision::UpToDate(1),
        );
    }

    #[test]
    fn ahead_of_bundled_skips_when_not_full() {
        // A future release shouldn't trigger a refresh on an older binary.
        assert_eq!(
            project_refresh_decision(Some(5), 1, false),
            ProjectRefreshDecision::UpToDate(5),
        );
    }

    #[test]
    fn behind_bundled_triggers_refresh_without_full() {
        assert_eq!(
            project_refresh_decision(Some(1), 2, false),
            ProjectRefreshDecision::Refresh {
                from: 1,
                to: 2,
                forced: false,
            },
        );
    }

    #[test]
    fn full_flag_forces_refresh_even_at_version() {
        // The Phase 4 acceptance criterion: `--full` forces the refresh
        // when integration-versions already match.
        assert_eq!(
            project_refresh_decision(Some(1), 1, true),
            ProjectRefreshDecision::Refresh {
                from: 1,
                to: 1,
                forced: true,
            },
        );
    }

    #[test]
    fn full_flag_forces_refresh_even_when_project_is_ahead_of_bundled() {
        // Project somehow runs a newer integration version than the binary
        // (older binary copy on PATH after a partial install). `--full` should
        // still drive the binary's bundled assets in, and mark it `forced`.
        let d = project_refresh_decision(Some(7), 5, true);
        match d {
            ProjectRefreshDecision::Refresh { from, to, forced } => {
                assert_eq!(from, 7);
                assert_eq!(to, 5);
                assert!(
                    forced,
                    "ahead-of-bundled refresh under --full must be marked forced"
                );
            }
            other => {
                panic!("expected forced refresh on downgrade, got {other:?}")
            }
        }
    }

    #[test]
    fn full_flag_does_not_mark_genuine_upgrade_as_forced() {
        // `forced: true` means "we refreshed because the user asked, not
        // because there was a version diff". A genuine 1→2 jump with
        // --full should still report forced=false to keep the UX truthful.
        assert_eq!(
            project_refresh_decision(Some(1), 2, true),
            ProjectRefreshDecision::Refresh {
                from: 1,
                to: 2,
                forced: false,
            },
        );
    }

    // ---- Phase 4.3: VersionCache backward-compat ----

    #[test]
    fn version_cache_round_trips_with_new_fields() {
        let cache = VersionCache {
            whetstone_latest: "0.99.0".into(),
            rtk_latest: Some("0.42.3".into()),
            rtk_current: Some("0.42.3".into()),
            headroom_latest: Some("0.23.0".into()),
            headroom_current: Some("0.23.0".into()),
            claude_code_latest: Some("2.1.172".into()),
            claude_code_current: Some("2.1.153".into()),
            icm_latest: Some("0.10.61".into()),
            icm_current: Some("0.10.43".into()),
            integration_version_bundled: Some(INTEGRATION_VERSION),
            integration_version_project: Some(1),
            timestamp: 1_700_000_000,
        };

        let json = serde_json::to_string(&cache).unwrap();
        let parsed: VersionCache = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed.integration_version_bundled,
            Some(INTEGRATION_VERSION)
        );
        assert_eq!(parsed.integration_version_project, Some(1));
        assert_eq!(parsed.claude_code_latest, Some("2.1.172".into()));
        assert_eq!(parsed.claude_code_current, Some("2.1.153".into()));
        assert_eq!(parsed.icm_latest, Some("0.10.61".into()));
        assert_eq!(parsed.icm_current, Some("0.10.43".into()));
    }

    #[test]
    fn version_cache_parses_legacy_payload_without_integration_fields() {
        // Caches written by pre-Phase-4 binaries don't have the
        // integration_version_* keys. They must still deserialise.
        let legacy = r#"{
            "whetstone_latest": "0.99.0",
            "rtk_latest": "0.42.3",
            "rtk_current": "0.42.3",
            "headroom_latest": "0.23.0",
            "headroom_current": "0.23.0",
            "timestamp": 1700000000
        }"#;

        let parsed: VersionCache = serde_json::from_str(legacy).unwrap();
        assert_eq!(parsed.integration_version_bundled, None);
        assert_eq!(parsed.integration_version_project, None);
        assert_eq!(parsed.claude_code_latest, None);
        assert_eq!(parsed.claude_code_current, None);
    }
}
