# Design

## Context

See `proposal.md` for motivation and capability overview, and `specs/cli-entrypoint-and-modes/spec.md` for normative behavior.

Waves 1–6 have already delivered all underlying subsystems:
- **Wave 1 (`src/cli/mod.rs`, `tests/harness/`)**: `clap` 4 parser scaffold, `panic = "unwind"` release profile, `run_with_panic_guard()`, `run_with_io(...)`, canonical payload corpus, replay harness, and `scripts/bench-cold-start.sh` (`<20ms` p95 warm target).
- **Wave 2 (`src/config/`)**: `resolve_config_path`, `load_config` (Safe Config Recovery + `DEGRADED_CONFIG_BADGE = "[!CFG]"`), `save_config` (`SaveOptions::allow_overwrite_corrupt`), `PresetCatalog`, `export_portable`, `import_config` (`ImportMode::Replace | Merge`), and `inspect_import_safety`.
- **Wave 3 (`src/ingest/`)**: `ingest_from_bytes` / `ingest_payload`, demand-driven collectors (`B1`, `C1`–`C3`, `D5`), `DEFAULT_GIT_TIMEOUT_MS = 400ms`, and `DiskCache`.
- **Wave 4 (`src/host/`)**: `resolve_host_settings_path`, `displaced_hooks_sidecar_path`, `format_hook_command`, `install_hook`, `configure_status_line`, `toggle_hook`, `uninstall_hook`, and strictly read-only `diagnose_host` (`HostReport` / `HostDiagnostic` / `diagnostic_codes`).
- **Wave 5 & Wave 6 (`src/widgets/`, `src/render/`)**: `MockScenario`, `RenderEngine::with_builtins()`, `RenderOptions`, `render_status_line`, and `render_title`.

Wave 7 replaces the Wave 1 piped stubs in `src/cli/` with the live end-to-end execution pipeline, adds non-interactive utility subcommands, preserves the Wave 8 `crate::tui::run_workbench()` entry seam, and updates the Wave 1 binary replay tests/snapshots to verify real rendered output and `<20ms` p95 latency.

## Goals / Non-Goals

**Goals:**
- Unify argument parsing, TTY/mode routing, live piped rendering, circuit-breaker safeguards, and utility subcommands under a clean modular `src/cli/` architecture.
- Guarantee zero non-zero exits and bounded execution time (`<= 1,500ms` hard cap) on piped `statusLine` and `--title` paths without introducing an async runtime.
- Keep `src/cli/` cleanly injectable (`CliEnv` / `run_with_io`) so all subcommands, TTY combinations, deadlines, and error paths are unit- and integration-tested deterministically without mutating user home directories.
- Preserve `<20ms` p95 warm-cache piped cold-start latency and strict terminal isolation (`crate::tui` never touched on piped paths).

**Non-Goals:**
- Implementing the Wave 8 interactive Ratatui workbench UI (Wave 7 keeps the clean `crate::tui::run_workbench()` hook).
- Adding new third-party dependencies (zero new crates in `Cargo.toml`; everything uses `clap`, `serde_json`, `std::thread`, and existing workspace modules).
- Introducing background daemons or network polling.

## Decisions

### Decision 1: Modular `src/cli/` Layout & Injectable `CliContext`
- **Choice:** Expand `src/cli/` from a single file into cohesive modules:
  - `src/cli/mod.rs` — `Cli` / `Command` `clap` structs, `ExecutionMode` resolution, `run_with_panic_guard`, `run_with_io`, and `CliEnv` (injectable env lookup, current executable path, TTY flags for `stdin`/`stdout`, deadline duration, cache dir override).
  - `src/cli/piped.rs` — Bounded `stdin` reader (`1 MiB` cap), 1,500ms deadline-guarded worker execution, config load + `[!CFG]` line-1 degraded badge injection (statusLine only), Wave 3 ingestion with remaining-budget `git_timeout`, and Wave 6 `RenderEngine` output formatting.
  - `src/cli/host_cmd.rs` — `install` and `uninstall` subcommands delegating to `src/host/`.
  - `src/cli/transfer_cmd.rs` — `export` and `import` subcommands delegating to `src/config/transfer.rs` and `src/config/io.rs`.
  - `src/cli/preview.rs` — `preview` subcommand (`--scenario` / `--payload` / `--stdin`, `--width`, `--title`, `--preset`, `--plain`).
  - `src/cli/doctor.rs` — Strictly read-only `doctor` subcommand (`Host`, `Config`, `Environment`, `Render Timing` sections, human + `--json` serialization).
- **Rationale:** Keeps every concern small, independently reviewable, and testable in isolation across the 3 phases without a monolithic `cli/mod.rs`.
- **Alternatives Considered:** Keeping everything in `src/cli/mod.rs` (would exceed ~1,500+ lines and tangle piped rendering with subcommand formatting).

### Decision 2: Mode Routing Precedence & TTY Edge Cases (D-001)
- **Choice:**
  1. Explicit subcommands (`install`, `uninstall`, `export`, `import`, `preview`, `doctor`) ALWAYS take precedence over `stdin` TTY detection.
  2. With no subcommand:
     - `--title` -> `ExecutionMode::PipedTitle` (regardless of TTY state, preserving Wave 1 compatibility and enabling explicit CLI tests).
     - `!stdin_is_terminal` -> `ExecutionMode::PipedStatusLine`.
     - `stdin_is_terminal && stdout_is_terminal` -> `ExecutionMode::InteractiveTui` (delegates to `crate::tui::run_workbench()`).
     - `stdin_is_terminal && !stdout_is_terminal` -> print a clear diagnostic explaining that interactive TUI requires a terminal `stdout` (suggesting `preview` or piped input) to `stderr` and exit `2`.
  3. Global `--config <path>` (`global = true` in `clap`) works uniformly across piped modes, interactive TUI launch (threaded into config loading), and all subcommands.
  4. `preview` uses mutually exclusive input flags (`clap::ArgGroup`): `--scenario <name>` (default `working`), `--payload <path>`, or `--stdin`.
- **Rationale:** Prevents CI/scripts with redirected `/dev/null` stdin from misrouting subcommands into piped render mode, prevents TUI escape codes from corrupting redirected stdout pipes, and makes `preview` behavior explicit and predictable.
- **Alternatives Considered:** Implicitly sniffing stdin inside `preview` (fragile in CI where stdin is closed) or adding `--tui`/`--render` force flags (unnecessary complexity).

### Decision 3: Piped Execution Deadline (1,500ms), 1 MiB Stdin Cap & Degraded Badge Rendering (D-002)
- **Choice:**
  - Cap piped `stdin` reads at `MAX_PIPED_STDIN_BYTES = 1024 * 1024` (1 MiB) via `Read::take(MAX_PIPED_STDIN_BYTES + 1)`; if input exceeds 1 MiB, treat as safely degraded empty/truncated input rather than OOMing.
  - Enforce a hard wall-clock deadline (`DEFAULT_PIPED_DEADLINE = Duration::from_millis(1_500)`) around the piped render pipeline using a single worker thread (`std::thread::spawn`) + `std::sync::mpsc::channel` + `recv_timeout(deadline)`.
  - Inside the worker, clamp `IngestOptions::git_timeout` to `min(DEFAULT_GIT_TIMEOUT_MS, remaining_budget.saturating_sub(50ms))` so Git never outlives the deadline.
  - On `recv_timeout` expiration, emit best-effort safe fallback output (empty or minimal plain fallback without blocking to join a wedged stdin/disk thread) and return `ExitCode::SUCCESS`.
  - When `ConfigStatus::Degraded(_)` occurs during piped `statusLine` rendering, prepend `DEGRADED_CONFIG_BADGE` (`"[!CFG]"`) cleanly to line 1 (respecting `terminal_width` budget) while leaving `--title` output completely unadorned.
  - Keep `panic = "unwind"` + `run_guarded` + silent panic hook in piped mode so unexpected panics always exit `0` with empty `stderr`.
  - Note on `std::io::stdin()` thread ownership: when reading real process `stdin` inside the deadline worker, spawn the worker with `io::stdin()` (owned handle) and `recv_timeout`, leaving `run_with_io` testable with an injectable deadline + mock reader.
- **Rationale:** Zero async runtime overhead keeps cold start well below 20ms while providing a real 3.3x safety buffer beneath Antigravity CLI's 5-second hard kill switch.
- **Alternatives Considered:** Adding Tokio (unacceptable binary size and cold-start cost) or relying solely on Wave 3's 400ms Git timeout (leaves hung stdin or slow filesystems unguarded).

### Decision 4: Host (`install` / `uninstall`) & Portable Config (`export` / `import`) CLI Surface (D-003)
- **Choice:**
  - `install`:
    - Target selection: `--status-line`, `--title`, or `--all` (default: `--status-line` when neither flag is passed).
    - `statusLine` options: `--padding <u32>`, `--stack-with-default <bool>` (or `--stack-with-default` flag), `--disabled` (optional initial enabled=false).
    - Command formatting: `--command-strategy <auto|bare|absolute>` (default `auto`), `--forward-config` (forwards `--config <path>` into the installed hook command when `--config` is active).
    - Conflict handling: `--force` (delegates to `InstallHookRequest::force`, snapshotting displaced external hooks in Wave 4's sidecar).
    - Host settings override: `--agy-settings <path>` (forwards to `resolve_host_settings_path`).
  - `uninstall`:
    - Target selection: `--status-line`, `--title`, or `--all` (default: `--status-line` when neither flag is passed).
    - `--force` (allows removing external/malformed hook), `--restore-previous` (restores sidecar snapshot), `--agy-settings <path>`.
  - `export`:
    - `export [--output <path>]` — loads active config via `--config` / default path, runs `export_portable(&config)`, writes to `stdout` (default) or atomically/directly to `<path>`.
  - `import`:
    - `import <path|-> [--merge] [--allow-custom-commands] [--overwrite-corrupt]` — reads JSON from file or `stdin` (`-`), inspects via `import_config` (`ImportMode::Replace` default, `ImportMode::Merge` with `--merge`), aborts with exit `1` and lists every `ImportSafetyWarning` if any v2 `custom_command` is detected without `--allow-custom-commands`, and saves via `save_config(..., SaveOptions { allow_overwrite_corrupt })`.
- **Rationale:** Exposes 100% of Wave 2 and Wave 4 capabilities for dotfiles, scripting, and headless CI without duplicating business logic.
- **Alternatives Considered:** Keeping `export`/`import` TUI-only (forces users to open a TUI just to sync dotfiles).

### Decision 5: Read-Only `doctor` Report Structure, JSON Schema & Exit Codes (D-004)
- **Choice:**
  - `doctor [--json] [--agy-settings <path>]` performs strictly read-only checks (never creates or modifies `settings.json`, config files, or backups):
    1. **Host (`agy` `settings.json`)**: calls `diagnose_host(&settings_path, &sidecar_path, &cmd_env)` and renders every `HostDiagnostic` (`severity`, `code`, `hook`, `message`, `remediation`), explicitly preserving boolean `statusLine` misconfiguration, broken command paths, sidecar availability, and 30-failure circuit-breaker recovery hints.
    2. **Config (`agy-statusline` `settings.json`)**: checks path resolution and calls `load_config` in read-only inspection mode (wait: note `load_config` auto-migrates legacy v0 files on disk — so `doctor` SHALL inspect config read-only without persisting migrations, reporting legacy v0 files as `Warn` with remediation to save/upgrade, `Healthy`/`DefaultNewFile` as `Ok`, and `Degraded` as `Error`!).
    3. **Environment**: probes `git --version` via `run_command_with_timeout` (bounded timeout, non-fatal `Warn` if missing), checks resolved cache directory writability/readability without leaving stale files, and reports effective `NO_COLOR`/`COLORTERM`/`TERM` color level detection.
    4. **Render Timing**: executes a real render of `MockScenario::Working` with the resolved config and measures elapsed time, reporting `Ok` (`<= 20ms`), `Warn` (`20ms < t <= 300ms`), or `Error` (`> 300ms`).
  - Human output renders 4 clear sections with `[OK]` / `[WARN]` / `[ERR]` badges and indented remediation lines. `--json` emits a stable structured JSON report (`overall_severity`, `sections`, `diagnostics`, `timing_ms`).
  - Exit code: `0` when no `Error` finding exists (`Ok` or `Warn`); `1` when any `Error` finding exists.
- **Rationale:** Guarantees `doctor` is truly side-effect-free even on legacy v0 configs, gives users copy-pasteable fixes for `"statusLine": true` and broken binaries, and integrates cleanly into automated checks.
- **Alternatives Considered:** Failing with exit `1` on warnings (noisy when users intentionally keep `title` disabled or uninstalled).

### Decision 6: Atomic 3-Phase Decomposition (D-005)
- **Choice:** Decompose Wave 7 into 3 sequential implementation phases:
  1. **`wave-7-phase-1-cli-routing-piped-render-and-safeguards`**:
     - `clap` CLI surface (`--config`, `--title`, subcommand stubs/routing) and injectable `CliEnv`.
     - Deterministic mode routing (subcommands > `--title` > non-TTY stdin > TTY stdin+stdout TUI; TTY stdin + non-TTY stdout error exit `2`).
     - Live piped `statusLine` + `--title` pipeline (`src/cli/piped.rs`): Safe Config Recovery with `[!CFG]` line-1 badge (clean `--title`), Wave 3 ingestion with remaining-budget Git timeout, Wave 6 `RenderEngine`, 1 MiB stdin cap, 1,500ms hard deadline worker, panic unwind guard, and terminal-escape isolation.
     - Update Wave 1 stub assertions (`tests/cli_stub.rs`) and `tests/replay_smoke.rs` snapshots to verify live rendered output, width compliance, plain `--title` purity, and zero terminal-control sequences.
  2. **`wave-7-phase-2-host-and-config-subcommands`**:
     - `src/cli/host_cmd.rs`: `install` and `uninstall` wired to Wave 4 (`--status-line`, `--title`, `--all`, `--force`, `--padding`, `--stack-with-default`, `--command-strategy`, `--forward-config`, `--restore-previous`, `--agy-settings`).
     - `src/cli/transfer_cmd.rs`: `export` (`--output`) and `import` (`<path|->`, `--merge`, `--allow-custom-commands`, `--overwrite-corrupt`) wired to Wave 2.
     - Integration tests covering host install/uninstall conflict guards, sidecar restore, portable export, Replace/Merge import, `custom_command` safety refusal, and `.corrupt.*.bak` overwrite protection.
  3. **`wave-7-phase-3-preview-doctor-and-e2e-verification`**:
     - `src/cli/preview.rs`: `preview` (`--scenario` / `--payload` / `--stdin`, `--width`, `--title`, `--preset`, `--plain`).
     - `src/cli/doctor.rs`: strictly read-only `doctor` (`Host`, `Config`, `Environment`, `Render Timing`, human + `--json`, exit code contract).
     - End-to-end binary CLI integration test suite (`tests/cli_e2e.rs`) covering all modes, flags, subcommands, deadline fallback, and cold-start benchmark verification (`scripts/bench-cold-start.sh` `<20ms` p95).
- **Rationale:** Phase 1 immediately turns the executable into a working end-to-end Antigravity CLI status line + title renderer; Phase 2 delivers all mutating management workflows with strong safety tests; Phase 3 completes diagnostic/preview UX and validates full-binary performance.

## Risks / Trade-offs

- **Updating Wave 1 replay snapshots (`tests/replay_smoke.rs`)** -> Wave 1's `replay_smoke` snapshots captured empty stub output and did not isolate `AGY_STATUSLINE_CONFIG` or `NO_COLOR`/`COLORTERM`. Mitigation: Phase 1 will ensure replay harness invocations use deterministic default config + color env so golden snapshots remain machine-independent across macOS/Linux/Windows CI.
- **Read-only guarantee in `doctor` on legacy v0 config** -> Calling `load_config` directly migrates v0 files on disk. Mitigation: Phase 3's `doctor` config check reads and validates via `migrate_raw_value` / `Config` deserialization in memory without calling disk-mutating migration paths.
- **Worker thread cleanup on piped deadline timeout** -> Blocking `stdin.read()` cannot be portably interrupted across OSes once wedged; returning immediately from `recv_timeout` and exiting the short-lived CLI process cleanly terminates the process without hanging `agy`. Mitigation: Document this behavior clearly and cover deadline expiration in unit tests using an injectable slow reader.
- **Cold-start latency regression after wiring live rendering** -> Loading config + rendering could threaten the `<20ms` p95 warm-cache target. Mitigation: Keep `src/tui` completely untouched on piped paths, avoid async runtimes, and verify `scripts/bench-cold-start.sh` in Phase 3.
