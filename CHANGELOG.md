# Changelog

All notable changes to whetstone will be documented in this file.

## [Unreleased]

## [3.19.2] - 2026-12-22

### Fixed

- install whetstone commands as skills, keep user skills on uninstall (#171)

### Changed

- bump serde from 1.0.229 to 1.0.230 (#170)
- bump chrono from 0.4.45 to 0.4.46 (#169)
- bump rusqlite from 0.43.0 to 0.44.0 (#168)
- bump which from 8.0.6 to 8.0.7 (#166)
- bump ureq from 3.5.2 to 3.6.0 (#167)
- bump serde_json from 1.0.154 to 1.0.157 (#165)
- refresh rtk instruction block to v2 condensed form (#164)

## [3.19.1] - 2026-12-06

### Fixed

- pin ANTHROPIC_BASE_URL via --settings so stale settings files can't bypass the proxy (#162)

## [3.19.0] - 2026-12-06

### Added

- run the headroom proxy on another machine over ssh (#159)

### Fixed

- audit findings — safe proxy kills, env allowlist, idle reaping (#160)
- watch the release run by id instead of prompting (#155)

### Changed

- bump clap from 4.6.9 to 4.6.10 (#158)
- bump anyhow from 1.0.104 to 1.0.105 (#157)
- bump clap from 4.6.7 to 4.6.9 (#156)

## [3.18.0] - 2026-11-24

### Added

- launch modal + background desktop notifier for updates (#153)

### Fixed

- point hero install command at GitHub raw install.sh (#145)

### Changed

- bump rusqlite from 0.41.1 to 0.43.0 (#152)
- bump ureq from 3.5.1 to 3.5.2 (#151)
- bump flate2 from 1.1.10 to 1.1.11 (#150)
- bump ureq from 3.5.0 to 3.5.1 (#149)
- bump rusqlite from 0.41.0 to 0.41.1 (#148)
- bump ureq from 3.4.2 to 3.5.0 (#147)
- bump rusqlite from 0.40.2 to 0.41.0 (#146)

## [3.17.0] - 2026-10-24

### Added

- warn on stale model pins; expose Headroom semantic cache toggle (#142)

### Fixed

- default to claude-opus-5-5 and refresh offline roster (#141)

### Changed

- raise version floor to 0.40.0 (#143)
- bump serde_json from 1.0.151 to 1.0.154 (#140)

### Changed

- the headroom version floor (`src/headroom.rs::MIN_VERSION`) is now `0.40.0`,
  up from `0.21.0`. 0.40.0 is the oldest release whose proxy is known to key
  the semantic cache on the full request shape — `output_config` included — so
  a structured-output reply cannot be replayed from an entry built for a
  different schema (#137). Installs below the floor are upgraded by `whetstone
  setup` / `install-tools` / `doctor --fix` instead of being reported healthy
- default model is now `claude-opus-5-5`, and the offline model roster carries
  the current generation only (Opus 5.5/5, Sonnet 5.5/5, Haiku 5.5, Fable
  5.1/5) instead of 4.x releases
- the launch-time model-update prompt now also runs when the models API is
  unreachable, comparing the in-use model against that static roster, so a pin
  left behind by an earlier release gets an upgrade offer instead of booting
  silently

### Added

- `whetstone settings` exposes **Headroom Semantic Cache**
  (`HEADROOM_CACHE_ENABLED`), an opt-out that turns off Headroom's replay of
  cached responses for identical requests, so a retry can produce a fresh
  generation while debugging model output (#137)
- startup notice when the model about to launch comes from a project or global
  `api_model` pin that Anthropic's models list has retired or superseded. Names
  the model, which file the pin lives in, what to move to, and how to change
  it. Covers the paths the update modal cannot — non-interactive launches,
  projects with no v3 manifest, dismissed ids, and pins whose family is gone

## [3.16.0] - 2026-10-01

### Added

- launch headroom with --no-rate-limit (#138)

### Changed

- attest build provenance for release artifacts (#135)

## [3.15.3] - 2026-09-18

### Fixed

- fetch tags before computing changelog diff (#131)

### Changed

- bump clap from 4.6.6 to 4.6.7 (#130)

## [3.15.2] - 2026-09-17

### Fixed

- re-release of v3.15.0 (release workflow fix)

## [3.15.1] - 2026-09-17

### Fixed

- re-release of v3.15.0 (release workflow fix)

## [3.15.0] - 2026-09-17

### Added

- add Tool Search toggle and Headroom rollout/shaper knobs (#97)

### Fixed

- add scroll support and update model defaults to Opus (#125)
- correctly update mise-managed Claude Code installs (#98)

### Changed

- bump ureq from 3.4.1 to 3.4.2 (#124)
- bump ureq from 2.12.1 to 3.4.1 (#119)
- bump dirs from 6.0.0 to 7.0.0 (#118)
- bump serde_json from 1.0.149 to 1.0.151 (#116)
- bump tar from 0.4.45 to 0.4.46 (#117)
- bump rusqlite from 0.31.0 to 0.40.2 (#115)
- bump actions/checkout from 4 to 7 (#101)
- bump actions/upload-artifact from 4 to 7 (#102)
- bump softprops/action-gh-release from 2 to 3 (#103)
- bump which from 6.0.3 to 8.0.6 (#113)
- bump clap from 4.6.1 to 4.6.6 (#108)
- bump crossterm from 0.28.1 to 0.29.0 (#110)
- bump serde from 1.0.228 to 1.0.229 (#107)
- bump ratatui from 0.30.0 to 0.30.2 (#111)
- bump actions/download-artifact from 4 to 8 (#104)
- bump anyhow from 1.0.102 to 1.0.104 (#106)
- bump chrono from 0.4.44 to 0.4.45 (#109)
- bump flate2 from 1.1.9 to 1.1.10 (#112)
- bump dirs from 5.0.1 to 6.0.0 (#114)

## [3.14.2] - 2026-09-01

### Added

- add Tool Search toggle and Headroom rollout/shaper knobs (#97)

### Fixed

- correctly update mise-managed Claude Code installs (#98)

## [3.14.1] - 2026-08-23

### Added

- add Headroom Savings Profile setting
- kill registered proxies on global uninstall
- per-config proxy selection; drop memory-conflict prompt
- prune + reuse/spawn resolve orchestrator
- launch-order 8787 port anchor
- add lockfile guard for the registry
- add proxy registry load/save
- add ProxySpec config fingerprint
- add install-tools command and doctor startup/extras verification (#89)
- add HEADROOM_BEACON opt-out toggle to settings (#87)

### Fixed

- point wrap claude at the managed per-config proxy port (#95)
- tolerate transient probe + surface registry save errors
- remove dead test scaffolding struct
- add PID ownership check to lockfile guard, fix deadline check, and remove unused imports

### Changed

- use fixed-size arrays for mode/profile consts
- per-config proxy plan + launch-order anchor spec refinement
- per-config headroom proxy reuse design

## [3.14.0] - 2026-08-23

### Added

- add Headroom Savings Profile setting
- kill registered proxies on global uninstall
- per-config proxy selection; drop memory-conflict prompt
- prune + reuse/spawn resolve orchestrator
- launch-order 8787 port anchor
- add lockfile guard for the registry
- add proxy registry load/save
- add ProxySpec config fingerprint
- add install-tools command and doctor startup/extras verification (#89)
- add HEADROOM_BEACON opt-out toggle to settings (#87)

### Fixed

- tolerate transient probe + surface registry save errors
- remove dead test scaffolding struct
- add PID ownership check to lockfile guard, fix deadline check, and remove unused imports

### Changed

- use fixed-size arrays for mode/profile consts
- per-config proxy plan + launch-order anchor spec refinement
- per-config headroom proxy reuse design

## [3.13.0] - 2026-08-23

### Added

- kill registered proxies on global uninstall
- per-config proxy selection; drop memory-conflict prompt
- prune + reuse/spawn resolve orchestrator
- launch-order 8787 port anchor
- add lockfile guard for the registry
- add proxy registry load/save
- add ProxySpec config fingerprint
- add install-tools command and doctor startup/extras verification (#89)
- add HEADROOM_BEACON opt-out toggle to settings (#87)

### Fixed

- tolerate transient probe + surface registry save errors
- remove dead test scaffolding struct
- add PID ownership check to lockfile guard, fix deadline check, and remove unused imports

### Changed

- per-config proxy plan + launch-order anchor spec refinement
- per-config headroom proxy reuse design

## [3.12.0] - 2026-08-23

### Added

- add install-tools command and doctor startup/extras verification (#89)
- add HEADROOM_BEACON opt-out toggle to settings (#87)

### Added

- `whetstone install-tools` — install or repair every managed dependency
  (headroom, rtk, claude code, memory provider), re-run their `init` hooks,
  and resync the project manifest; `--force` reinstalls everything
- `whetstone doctor` now checks that the managed dependencies still exist
  before inspecting `~/.claude/settings.json`, offers to reinstall the missing
  ones (`--fix` skips the prompt), and reports missing system prerequisites
- launching a managed tool that was uninstalled now offers to reinstall it
  instead of failing with a bare `exec` error

- `whetstone doctor` now verifies that headroom actually **starts**: it probes
  the running proxy, or spawns a throwaway one on a free port with the same
  args and env whetstone launches with, and reports headroom's own startup
  error when it dies. A start blocked by a rollout-gated flag (e.g.
  `read_maturation` in `~/.headroom/settings.json`) is offered for removal —
  `--fix` removes it, with a backup, and re-checks

### Fixed

- whetstone now verifies headroom's *extras*, not just its version: an install
  recorded by uv without `proxy`/`code`/`mcp` is reported by `doctor` and
  reinstalled as `headroom-ai[proxy,code,mcp]` instead of passing as healthy

## [3.11.0] - 2026-08-20

### Added

- add HEADROOM_BEACON opt-out toggle to settings (#87)

## [3.10.1] - 2026-08-10

### Added

- add configurable Claude Code edit mode setting (#81)

### Fixed

- actually check and upgrade ICM in whetstone update (#85)
- pin Headroom memory to a global root, stop cross-project litter (#83)
- stop passing --no-rtk to headroom wrap (#79)
- stop v3 slash commands from triggering false v2 migration (#78)

## [3.10.0] - 2026-08-10

### Added

- add configurable Claude Code edit mode setting (#81)

### Fixed

- pin Headroom memory to a global root, stop cross-project litter (#83)
- stop passing --no-rtk to headroom wrap (#79)
- stop v3 slash commands from triggering false v2 migration (#78)

## [3.9.0] - 2026-08-06

### Added

- add configurable Claude Code edit mode setting (#81)

### Fixed

- stop passing --no-rtk to headroom wrap (#79)
- stop v3 slash commands from triggering false v2 migration (#78)

## [3.8.1] - 2026-08-06

### Fixed

- stop passing --no-rtk to headroom wrap (#79)
- stop v3 slash commands from triggering false v2 migration (#78)

## [3.8.0] - 2026-08-04

### Added

- add curated HEADROOM_* knobs to settings TUI (#75)
- headroom_env launch passthrough + 80-char reflow (#74)
- launch-time model-update prompt (#72)
- scope uninstall into project/global; add Anthropic API URL setting (#71)

### Changed

- add superpowers planning and spec for model-update-prompt (#73)

### Added

- Launch-time model-update prompt: when Anthropic ships a model newer than the one this project runs — or a brand-new model family — `whetstone` shows a full-screen modal offering to pin it as the project default, use it for one session only, or dismiss it. Dismissals are remembered per-project (`dismissed_models` in `.claude/whetstone.json`). The prompt is skipped when non-interactive, offline, not a v3 project, or when `--model` is passed explicitly.
- Anthropic API URL setting in `whetstone settings` — a custom upstream Anthropic API URL for the Headroom proxy, exported as `ANTHROPIC_TARGET_API_URL` before launch (project- or global-scoped; an externally-set env var takes precedence)
- Opinionated Headroom launch defaults with full override control: whetstone
  now sets `HEADROOM_CODE_AWARE_ENABLED=1` (and suppresses Headroom's own
  memory tools when ICM is the provider) alongside the existing `agent-90`
  savings profile. Every Headroom knob is overridable via a `headroom_env`
  map in `.claude/whetstone.json` or `~/.whetstone/settings.json`
  (project-over-global), with external `HEADROOM_*` env vars winning over
  both. `HEADROOM_PORT` stays whetstone-owned.

### Changed

- Split `whetstone uninstall` into `whetstone project uninstall` (removes per-project files) and `whetstone global uninstall` (removes the whetstone binary, RTK, and Headroom). The top-level `uninstall` command is deprecated: it now removes nothing and prints guidance toward the two scoped commands.

## [3.7.0] - 2026-07-02

### Added

- add --memory flag and Headroom Memory setting (#67)

### Fixed

- re-sync headroom MCP on update; prefer newest Sonnet as default model (#68)

## [3.6.2] - 2026-06-28

### Added

- integrate self-update and migration into setup command (#62)
- settings TUI with global/project layering (#57)

### Fixed

- store changelog regex patterns in variables for bash compatibility

### Changed

- update the claude models (#64)

## [3.6.1] - 2026-06-28

### Added

- integrate self-update and migration into setup command (#62)
- settings TUI with global/project layering (#57)

### Fixed

- store changelog regex patterns in variables for bash compatibility

### Changed

- update the claude models (#64)

## [3.6.0] - 2026-06-28

### Added

- integrate self-update and migration into setup command (#62)
- settings TUI with global/project layering (#57)

### Fixed

- store changelog regex patterns in variables for bash compatibility

## [3.5.2] - 2026-06-23

### Added

- settings TUI with global/project layering (#57)

### Fixed

- store changelog regex patterns in variables for bash compatibility

## [3.5.1] - 2026-06-15

### Added

- settings TUI with global/project layering

## [3.5.0] - 2026-06-15

### Added

- prompt to run setup in unconfigured projects

### Fixed

- pass --no-proxy so headroom wrap never hot-restarts the proxy
- start headroom proxy with HEADROOM_SAVINGS_PROFILE

## [3.4.0] - 2026-06-12

### Fixed

- conditional --savings-profile and installMethod mismatch fix

## [3.3.0] - 2026-06-11

### Changed

- version bump (no user-facing changes)

## [3.2.0] - 2026-06-11

### Added

- detect and fix stale headroom pip installs shadowing uv-managed binary
- detect and fix stale Claude Code native binary installs

### Fixed

- clause update logic

## [3.1.3] - 2026-06-09

### Fixed

- correct MIN_VERSION grep patterns in metadata generation

## [3.1.2] - 2026-06-09

### Added

- metadata-driven dynamic site content

## [3.1.1] - 2026-06-08

### Added

- ratatui inline viewport for wizard, pin default model

## [3.1.0] - 2026-06-08

### Added

- site changelog driven from CHANGELOG.md
- drive Releases section from CHANGELOG.md

## [3.0.0] - 2026-06-08

### BREAKING — read this before upgrading from v2

v3 is a structural rewrite. **`whetstone setup` will refuse to silently install
over a v2 project** and hand off to `whetstone migrate` instead. Migrating is
one command, archive-backed, and reversible. See the
[Migration Guide](docs/migration.md).

- **AutoMem provider removed.** `MemoryProvider` is now `{ Icm, Skip }`. The
  `mcpServers.memory` block is torn out of `~/.claude/settings.json` (backed up
  in the migration archive) and the external FalkorDB + Qdrant service, if
  one was running, is no longer in whetstone's blast radius — tear it down
  yourself.
- **Whetstone no longer bundles skills, rules, or hook scripts.** The five
  hand-rolled `assets/hooks/*.sh` scripts, the 20-skill / 8-rule
  `assets/skills/` + `assets/rules/` trees, the `MEMSTACK.md` shim, and the
  `whetstone`-managed entries in `~/.claude/settings.json` are all gone. ICM
  owns its own assets; whetstone delegates to `icm init --mode standard`.
- **Hooks are tool-managed.** `~/.claude/settings.json` is no longer
  hand-merged by whetstone. `rtk init --auto-patch` and `icm init` write
  their own hook entries; `whetstone doctor` inspects ordering and reports
  drift.
- **Migration is required.** Existing v2 installs (detected by
  `.claude/memstack/`, the v2 hook scripts, the AutoMem MCP block, or the
  v2-flavoured skills/rules layout) must run `whetstone migrate` before any
  v3 command will configure them. `whetstone setup` auto-detects v2 and
  routes to `migrate`. `--rollback <id>` restores the v2 state byte-for-byte
  (except the external AutoMem service).
- **`config.local.json` removed.** Replaced by `.claude/whetstone.json`
  (schema version, integration version, provider, tool versions, timestamps).
- **Hardcoded `--model` injection removed.** `whetstone claude` no longer
  forces a specific model; Claude Code's own settings choose it.

### Added

- **`whetstone migrate`** — staged, reversible v2 → v3 migration with
  `--dry-run`, `-y`, and `--rollback <id>`. Archives backups under
  `.whetstone/migration-<id>/`. See `docs/migration.md`.
- **`whetstone doctor`** — inspects installed tool versions,
  `~/.claude/settings.json` hooks, and the per-project manifest.
- **`whetstone dashboard`** — TUI for installed tool versions vs. pinned
  floors.
- **`whetstone stats`** — token-savings summary from RTK + Headroom stats
  endpoints.
- **`whetstone setup` auto-detects v2** and hands off to `migrate` in both
  the wizard and headless paths.
- **`install.sh` re-execs `whetstone setup` against `/dev/tty`** so the TUI
  wizard actually runs under `curl | bash`; offers to install `uv` instead
  of aborting the preflight.
- **`whetstone` (default cmd) waits for the proxy before exec'ing claude**
  so the first API call doesn't fire against a dead `ANTHROPIC_BASE_URL`.

### Changed

- **v3 phase 1 — thin orchestrator**: whetstone no longer hand-writes
  `~/.claude/settings.json` hooks. Setup delegates to `rtk init --auto-patch`
  and `icm init --mode standard`. New `whetstone doctor` subcommand inspects
  hook ordering and reports drift.
- **`whetstone.json` manifest**: replaces `config.local.json`. Records
  schema version, integration version, provider, tool versions, and
  timestamps. Lives at `.claude/whetstone.json`.
- **MemoryProvider** collapsed to `{ Icm, Skip }` — AutoMem install path,
  `preflight::check_npm`, and AutoMem detection removed.

### Removed

- All five `assets/hooks/*.sh` scripts and `src/hooks.rs` — the tools own
  their own Claude Code hooks now.
- Hardcoded `--model` injection in `wrapper.rs`. Claude Code's own
  settings choose the model. Model-upgrade prompt + dismissal-file
  machinery removed.

### Fixed

- **RTK `MIN_VERSION`**: was `0.39.0`, which never shipped — every
  `install()` re-installed. Raised to `0.42.0` (interface-contract pin).
- **`whetstone update --full`**: flag was previously ignored. Now forces
  a refresh of `rtk` and `headroom` even when up-to-date.
- **Version drift**: the marketing site reads `WHETSTONE_VERSION` from
  `site/src/version.js`, regenerated by `just release` from the repo-root
  `VERSION` file. No more hardcoded `2.2.2` in `Releases.jsx` /
  `InstallTerminal.jsx`.

## [2.3.2] - 2025-05-26

### Fixed

- Release workflow: give verify-release job explicit repo context so `gh release` commands work without a local git checkout.

## [2.3.1] - 2025-05-26

### Fixed

- Justfile release recipe corrections.

## [2.3.0] - 2025-05-25

### Added

- `whetstone version` command showing component versions with outdated indicators.
- TUI setup wizard.
- Suppressed noisy installer output during `whetstone update`.
