# Design

## Context

See `proposal.md` and parent design `openspec/changes/wave-7-cli-entrypoint-and-modes/design.md`.

Currently `src/cli/mod.rs` only parses `--title` and runs empty stubs (`run_piped_status_line_stub` / `run_piped_title_stub`). Phase 1 introduces the full top-level CLI parser and mode router, wires live piped `statusLine` and `--title` rendering through Waves 2, 3, 5, and 6 with circuit-breaker safeguards, and transitions Wave 1's stub tests and replay snapshots to live rendered output.

## Goals / Non-Goals

**Goals:**
- Define the unified `clap` CLI schema (`--config` global flag, `--title`, and subcommand dispatch shell ready for Phases 2 and 3).
- Enforce deterministic mode routing precedence (`Subcommand` > `--title` > non-TTY `stdin` > TTY `stdin` + TTY `stdout` TUI; TTY `stdin` + non-TTY `stdout` exits `2`).
- Wire `src/cli/piped.rs` end-to-end with Safe Config Recovery (`[!CFG]` line-1 badge on `statusLine` only), 1 MiB `stdin` cap, 1,500ms hard wall-clock deadline, remaining-budget Git timeout clamping, and panic unwind boundary.
- Keep all CLI routing, deadline expiry, and piped rendering deterministically testable via injectable `CliEnv`.
- Update `tests/cli_stub.rs`, `tests/harness/mod.rs`, and `tests/replay_smoke.rs` + golden snapshots to validate live output deterministically across machines and CI.

**Non-Goals:**
- Implementing `install`, `uninstall`, `export`, `import` (Phase 2) or `preview`, `doctor` (Phase 3); in Phase 1, subcommand enum variants exist in `clap` (or dispatch cleanly with a clear Phase 2/3 placeholder error/exit if invoked directly before those phases land, keeping `--help` accurate). Wait—to avoid shipping broken stub subcommands in `--help` before Phases 2–3, let's check: Phase 1 can define the `Command` enum cleanly or keep `Option<Command>` extensible so Phases 2–3 simply plug in variants without breaking `Cli` signatures. Even better: define `ExecutionMode::Subcommand` + `Command` enum with clean modular dispatch or add the subcommands in Phases 2 & 3 while testing subcommand precedence with an internal/testable routing helper (or include the subcommand shell cleanly). Actually, having `pub enum Command` with `Install`, `Uninstall`, `Export`, `Import`, `Preview`, `Doctor` declared only as Phases 2 & 3 implement them—OR declaring `#[command(subcommand)] pub command: Option<Command>` with a `#[cfg(test)]` or real subcommand? Wait: if a user runs `agy-statusline --help` after Phase 1, showing unimplemented commands would be noisy; whereas if `ExecutionMode` already models `Subcommand` and `Cli` has `#[command(subcommand)] pub command: Option<Command>` (with empty/extensible enum or Phase 2/3 variants added cleanly), wait—`clap` `#[derive(Subcommand)]` accepts an empty enum or we can keep `Command` ready in Phase 1 or wait: in `specs/cli-routing-and-piped-render/spec.md`, Scenario 1 says "WHEN a caller invokes `agy-statusline` with a recognized subcommand while `stdin` is not a TTY". Let's make sure `resolve_mode` explicitly takes `has_subcommand: bool` (or `&Cli` with `command.is_some()`), AND let's check whether Phase 1 should include a real lightweight subcommand or define `Command` variants! Wait: in Wave 7, Phases 1, 2, and 3 are executed sequentially right back-to-back before Wave 7 finishes! Having `Command` declared in `src/cli/mod.rs` (or a minimal `Command` enum where Phase 2 adds `Install`/`Uninstall`/`Export`/`Import` and Phase 3 adds `Preview`/`Doctor`)—wait: if `resolve_mode` handles `cli.command.is_some()` AND `Cli` has `#[command(subcommand)] pub command: Option<Command>`, let's include a unit-tested `resolve_mode_parts(has_subcommand, title, stdin_is_terminal, stdout_is_terminal)` AND keep `Command` clean (no broken unimplemented subcommands exposed in `--help` in Phase 1—or wait: `clap` 4 supports `#[derive(Subcommand)]` only on non-empty enums!). Good catch! In `clap` 4, `#[derive(Subcommand)]` fails to compile on a 0-variant enum, so Phase 1 can expose `resolve_mode_with_subcommand(has_subcommand: bool, title: bool, stdin_is_terminal: bool, stdout_is_terminal: bool) -> ExecutionMode` (tested thoroughly in unit tests) and `ExecutionMode::Subcommand` variant ready for Phase 2 to attach `#[command(subcommand)] pub command: Option<Command>` cleanly with zero unimplemented stub commands in `--help`!

## Decisions

### Decision 1: Injectable `CliEnv` & Clean Mode Resolution
- **Choice:** Introduce `CliEnv` in `src/cli/mod.rs` encapsulating:
  - `stdin_is_terminal: bool`
  - `stdout_is_terminal: bool`
  - `env_lookup` (or snapshot of relevant env vars: `AGY_STATUSLINE_CONFIG`, `XDG_CONFIG_HOME`, `HOME`, `APPDATA`, `USERPROFILE`, `XDG_CACHE_HOME`, `LOCALAPPDATA`, `TMPDIR`, `NO_COLOR`, `COLORTERM`, `TERM`, `COLUMNS`, `PATH`)
  - `is_windows: bool`
  - `piped_deadline: Duration` (default `Duration::from_millis(1_500)`)
  - `cache_dir_override: Option<PathBuf>`
  - `now_epoch_ms: Option<u64>`
- Provide `resolve_mode(has_subcommand: bool, title: bool, stdin_is_terminal: bool, stdout_is_terminal: bool) -> ExecutionMode` where `ExecutionMode` has variants: `Subcommand`, `PipedStatusLine`, `PipedTitle`, `InteractiveTui`, `InteractiveTuiRequiresTtyStdout`.
- Preserve `run_with_panic_guard()` and `run_guarded(...)` as public APIs; keep `run_with_io(...)` ergonomic and add `run_with_env(...)` for full injectable testing.
- **Rationale:** Avoids mutating process-global env vars in parallel `cargo test` runs and makes every TTY/config/color/deadline branch 100% deterministic.

### Decision 2: Piped Execution Pipeline (`src/cli/piped.rs`)
- **Choice:**
  1. **Constants:** `MAX_PIPED_STDIN_BYTES: usize = 1024 * 1024` (1 MiB) and `DEFAULT_PIPED_DEADLINE: Duration = Duration::from_millis(1_500)`.
  2. **Bounded Stdin Read:** `read_bounded_stdin<R: Read>(reader: &mut R, limit: usize) -> StdinReadOutcome` using `reader.take((limit + 1) as u64)` so an oversized stream stops reading immediately after `limit + 1` bytes and returns `StdinReadOutcome::Oversized` (which degrades safely to empty payload rather than OOMing).
  3. **Hard Wall-Clock Deadline:**
     - `run_piped_with_deadline<R, F>(deadline, task)` executes the piped read + config load + ingest + render inside a spawned thread and waits on `mpsc::Receiver::recv_timeout(deadline)`.
     - For real process execution (`run_with_panic_guard`), pass owned `io::stdin()` into the worker thread so even a completely wedged `stdin` pipe is bounded by `DEFAULT_PIPED_DEADLINE`.
     - For `run_with_io` / `run_with_env` with borrowed `&mut R`, run the bounded read + deadline-budgeted pipeline (and expose `run_piped_owned_with_deadline` for direct slow-reader deadline tests with `R: Read + Send + 'static`).
     - Compute remaining deadline before calling `ingest_from_bytes`, clamping `IngestOptions::git_timeout = Duration::from_millis(DEFAULT_GIT_TIMEOUT_MS).min(remaining.saturating_sub(Duration::from_millis(50)))`.
     - On `RecvTimeoutError::Timeout` or worker panic/disconnect, emit empty/safe fallback output and exit `0`.
  4. **Config Load & Degraded Badge:**
     - Resolve config path via `resolve_config_path_with_env(cli.config.as_deref(), ...)`. If path resolution fails (e.g., missing `HOME`), fall back gracefully to `Config::default()` without crashing.
     - Call `load_config(&path)`.
     - In `StatusLine` mode, if `load_result.status.is_degraded()`, clone/mutate the in-memory `Config` to prepend a `WidgetInstance` (`widget_type: widget_ids::CUSTOM_TEXT`, `options["text"] = DEGRADED_CONFIG_BADGE`, `fg: Some(ColorSpec::Basic(BasicColor::Red))`, `bold: Some(true)`, `priority: Some(0)`) to `config.lines[0].widgets` (creating a default line if `config.lines` is empty). This guarantees `[!CFG]` renders on line 1, respects `NO_COLOR`/color downsampling, and obeys `terminal_width` truncation automatically.
     - In `Title` mode, NEVER inject `[!CFG]` so `--title` remains clean single-line plain text.
  5. **Render & Emit:**
     - Build `RenderOptions` from `CliEnv` (`color_env`, `home_dir`, `columns_env`).
     - Render via `RenderEngine::with_builtins()`.
     - For `StatusLine`: write `rendered.to_ansi_string()` (appending trailing `\n` when non-empty).
     - For `Title`: write `rendered.text` (appending trailing `\n` when non-empty).
     - Always flush and return `ExitCode::SUCCESS`, swallowing broken-pipe write errors cleanly.
- **Rationale:** Zero new dependencies, zero async runtime overhead, full compliance with Wave 2/3/5/6 contracts and Antigravity's 30-failure circuit breaker.

### Decision 3: Deterministic Binary Replay Harness & Terminal-Control Isolation Tests
- **Choice:**
  - Add `assert_no_terminal_control_sequences(output: &str) -> Result<(), String>` to `tests/harness/mod.rs` checking that no alternate-screen (`\x1b[?1049`), mouse-capture (`\x1b[?1000`..`\x1b[?1006`, `\x1b[?1015`), or terminal query (`\x1b[6n`, `\x1b[c`, `\x1b[>c`, `\x1b]10;?`, `\x1b]11;?`) escape sequences appear—while permitting normal SGR (`\x1b[...m`) and OSC 8 (`\x1b]8;;...\x1b\\`) sequences in `statusLine`.
  - Add `run_piped_isolated(args: &[&str], stdin_bytes: &[u8]) -> PipedRunResult` in `tests/harness/mod.rs` that sets deterministic environment variables (`AGY_STATUSLINE_CONFIG` to a guaranteed-nonexistent path, `HOME=/Users/dev`, `COLORTERM=truecolor`, `TERM=xterm-256color`, `PATH=""` so host git repo state never pollutes fixture snapshots, and removes `NO_COLOR`/`COLUMNS`/`XDG_CONFIG_HOME`).
  - Update `tests/cli_stub.rs` so `piped_status_line_exits_zero_without_terminal_control_sequences` verifies real rendered output contains expected content and passes `assert_no_terminal_control_sequences` (rather than forbidding SGR color escapes).
  - Update `tests/replay_smoke.rs` to use `run_piped_isolated` + `assert_no_terminal_control_sequences` and refresh the 22 golden snapshots under `tests/snapshots/replay_smoke/` to capture real live `statusLine` and `--title` outputs.
- **Rationale:** Keeps golden snapshots 100% deterministic across developer workstations and GitHub Actions CI while strictly validating terminal isolation and live rendering.

## Risks / Trade-offs

- **Empty `PATH` in `run_piped_isolated` on Windows** -> Setting `PATH=""` prevents spawning host `git` cleanly on all platforms without affecting the already-resolved absolute binary path passed to `Command::new(env!("CARGO_BIN_EXE_agy-statusline"))`.
- **Snapshot refresh scope** -> Refreshing the 22 Wave 1 stub `.snap` files in `tests/snapshots/replay_smoke/` is expected and planned because Wave 1 deliberately recorded empty stub output pending Wave 7 wiring.
