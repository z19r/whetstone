mod changelog;
mod claude_code;
mod cli;
mod config;
mod dashboard;
mod db;
mod doctor;
mod headroom;
mod headroom_env;
mod icm;
mod integrations;
mod memory;
mod memory_consolidate;
mod migrate;
mod model_update;
mod preflight;
mod proxy_registry;
mod release;
mod remote;
mod rtk;
mod settings;
mod setup;
mod shell;
mod stats;
mod tools;
mod ui;
mod uninstall;
mod update;
mod update_notify;
mod version;
mod wizard;
mod wrapper;

use clap::Parser;
use cli::{Cli, Command};

fn show_upgrade_banner(cmd: &Option<Command>) {
    let skip = matches!(
        cmd,
        Some(
            Command::Setup { .. }
                | Command::Update { .. }
                | Command::Version
                | Command::Dashboard
                | Command::Stats
                | Command::Migrate { .. }
                | Command::InstallTools { .. }
                | Command::UpdateWatch { .. }
        )
    );
    if skip {
        return;
    }
    let mut outdated = update_notify::pending(update::check_cached_upgrade());
    let launches_claude = matches!(
        cmd,
        None | Some(Command::Claude { .. } | Command::Code { .. })
    );
    if launches_claude && ui::is_interactive() {
        update_notify::prompt_at_launch(&outdated);
        update_notify::spawn_watcher(std::process::id());
        // The modal handled these; the banner keeps only the v2 notice.
        outdated.clear();
    }
    let v2_project = migrate::detect()
        .map(|d| d.needs_migration())
        .unwrap_or(false);
    ui::upgrade_banner(&outdated, v2_project);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SetupCheck {
    AlreadyConfigured,
    NotInteractive,
    NeedsSetup { offered: bool },
}

fn check_needs_setup(manifest_exists: bool, interactive: bool) -> SetupCheck {
    if manifest_exists {
        return SetupCheck::AlreadyConfigured;
    }
    if !interactive {
        return SetupCheck::NotInteractive;
    }
    SetupCheck::NeedsSetup { offered: false }
}

fn maybe_offer_setup() -> bool {
    let cwd = match std::env::current_dir() {
        Ok(d) => d,
        Err(_) => return false,
    };

    let manifest_exists = config::WhetstoneManifest::path_for(&cwd).exists();
    let interactive = ui::is_interactive();

    match check_needs_setup(manifest_exists, interactive) {
        SetupCheck::AlreadyConfigured | SetupCheck::NotInteractive => false,
        SetupCheck::NeedsSetup { .. } => {
            let project_name = cwd
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("this project");

            let prompt = format!("Set up whetstone for {project_name}?");
            if !ui::confirm(&prompt, true) {
                return true;
            }

            if let Err(e) =
                setup::run(false, "all", &setup::RemoteArg::default())
            {
                ui::fail(&format!("{e:#}"));
            }
            false
        }
    }
}

fn main() {
    let cli = Cli::parse();

    show_upgrade_banner(&cli.command);

    let memory = cli.memory;

    match cli.command {
        None => {
            if maybe_offer_setup() {
                return;
            }
            wrapper::wrap_claude(&[], memory);
        }
        Some(cmd) => match cmd {
            Command::Setup {
                full,
                headroom_extras,
                headroom_remote,
                remote_install,
            } => {
                let remote = setup::RemoteArg {
                    dest: headroom_remote,
                    install: remote_install,
                };
                if let Err(e) = setup::run(full, &headroom_extras, &remote) {
                    ui::fail(&format!("{e:#}"));
                }
            }
            Command::Uninstall => uninstall::run_deprecated_notice(),
            Command::Project { action } => match action {
                cli::ProjectCommand::Uninstall => {
                    if let Err(e) = uninstall::run_project() {
                        ui::fail(&format!("{e:#}"));
                    }
                }
            },
            Command::Global { action } => match action {
                cli::GlobalCommand::Uninstall => {
                    if let Err(e) = uninstall::run_global() {
                        ui::fail(&format!("{e:#}"));
                    }
                }
            },
            Command::Claude { args } | Command::Code { args } => {
                if maybe_offer_setup() {
                    return;
                }
                wrapper::wrap_claude(&args, memory);
            }
            Command::Proxy { args } => {
                if maybe_offer_setup() {
                    return;
                }
                wrapper::wrap_proxy(&args, memory);
            }
            Command::Rtk { args } => {
                if maybe_offer_setup() {
                    return;
                }
                wrapper::wrap_rtk(&args);
            }
            Command::UpdateWatch { pid } => update_notify::run_watcher(pid),
            Command::Version => {
                let outdated = update::check_cached_upgrade();
                let is_outdated =
                    |name: &str| outdated.iter().any(|c| c.name == name);

                let entries = vec![
                    ui::VersionEntry {
                        name: "whetstone",
                        version: Some(version::current().to_string()),
                        outdated: is_outdated("whetstone"),
                    },
                    ui::VersionEntry {
                        name: "claude code",
                        version: claude_code::installed_version(),
                        outdated: is_outdated("claude code"),
                    },
                    ui::VersionEntry {
                        name: "headroom",
                        version: headroom::installed_version(),
                        outdated: is_outdated("headroom"),
                    },
                    ui::VersionEntry {
                        name: "rtk",
                        version: rtk::installed_version(),
                        outdated: is_outdated("rtk"),
                    },
                ];
                ui::version_report(&entries);
            }
            Command::Update { full } => {
                if let Err(e) = update::run(full) {
                    ui::fail(&format!("{e:#}"));
                }
            }
            Command::Dashboard => {
                if let Err(e) = dashboard::run() {
                    ui::fail(&format!("{e:#}"));
                }
            }
            Command::Settings => {
                if let Err(e) = settings::run() {
                    ui::fail(&format!("{e:#}"));
                }
            }
            Command::Doctor {
                fix,
                headroom_extras,
            } => {
                let result = if fix {
                    doctor::run_fix(&headroom_extras)
                } else {
                    doctor::run()
                };
                if let Err(e) = result {
                    ui::fail(&format!("{e:#}"));
                }
            }
            Command::InstallTools {
                force,
                headroom_extras,
            } => {
                if let Err(e) =
                    tools::run_install_tools(force, &headroom_extras)
                {
                    ui::fail(&format!("{e:#}"));
                }
            }
            Command::Release { action } => {
                if let Err(e) = release::run(&action) {
                    ui::fail(&format!("{e:#}"));
                }
            }
            Command::ReleasePublish { action } => {
                if let Err(e) = release::run_publish(&action) {
                    ui::fail(&format!("{e:#}"));
                }
            }
            Command::ChangelogSync {
                input,
                output,
                limit,
            } => {
                if let Err(e) = run_changelog_sync(input, output, limit) {
                    ui::fail(&format!("{e:#}"));
                }
            }
            Command::Stats => {
                if let Err(e) = stats::run() {
                    ui::fail(&format!("{e:#}"));
                }
            }
            Command::Db { action } => {
                if let Err(e) = db::dispatch(action) {
                    ui::fail(&e.to_string());
                }
            }
            Command::Memory { action } => match action {
                cli::MemoryCommand::Consolidate { dry_run } => {
                    if let Err(e) = memory_consolidate::run_command(dry_run) {
                        ui::fail(&format!("{e:#}"));
                    }
                }
            },
            Command::Migrate {
                dry_run,
                yes,
                rollback,
            } => {
                let result = match rollback {
                    Some(id) => migrate::rollback(&id),
                    None => {
                        migrate::run(migrate::MigrateOptions { dry_run, yes })
                    }
                };
                if let Err(e) = result {
                    ui::fail(&format!("{e:#}"));
                }
            }
        },
    }
}

fn run_changelog_sync(
    input: Option<String>,
    output: Option<String>,
    limit: usize,
) -> anyhow::Result<()> {
    let cwd = std::env::current_dir()?;
    let input_path = input
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| cwd.join("CHANGELOG.md"));
    let output_path = output
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| cwd.join("site/src/changelog.js"));

    let entries = changelog::parse_file(&input_path, limit)?;
    let js = changelog::render_js(&entries);

    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&output_path, js)?;

    ui::ok(&format!(
        "changelog: {} -> {} ({} releases)",
        input_path.display(),
        output_path.display(),
        entries.len()
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn already_configured_skips_prompt() {
        assert_eq!(
            check_needs_setup(true, true),
            SetupCheck::AlreadyConfigured,
        );
    }

    #[test]
    fn already_configured_non_interactive_skips_prompt() {
        assert_eq!(
            check_needs_setup(true, false),
            SetupCheck::AlreadyConfigured,
        );
    }

    #[test]
    fn unconfigured_non_interactive_skips_prompt() {
        assert_eq!(check_needs_setup(false, false), SetupCheck::NotInteractive,);
    }

    #[test]
    fn unconfigured_interactive_needs_setup() {
        assert_eq!(
            check_needs_setup(false, true),
            SetupCheck::NeedsSetup { offered: false },
        );
    }
}
