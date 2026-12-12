# Proposal

## Why

Waves 1–6 have built configuration, ingestion, host integration, widgets, and rendering, while `src/cli/mod.rs` still serves empty Wave 1 piped stubs. Phase 1 wires the real end-to-end piped `statusLine` and `--title` rendering pipeline, deterministic TTY/subcommand mode routing, and circuit-breaker-safe deadline/size/panic safeguards so `agy-statusline` works live inside Antigravity CLI.

## What Changes

- Expand `src/cli/mod.rs` with the unified `clap` CLI parser (`--config <path>` global flag, `--title`, `--version`/`--help`, subcommand enum shell) and injectable `CliEnv` (`stdin`/`stdout` TTY flags, env lookup, deadline override, cache dir override).
- Implement deterministic mode routing: explicit subcommands always win over `stdin` TTY detection; without a subcommand, `--title` selects piped title mode, non-TTY `stdin` selects piped `statusLine` mode, TTY `stdin` + TTY `stdout` delegates to `crate::tui::run_workbench()`, and TTY `stdin` + non-TTY `stdout` prints an error to `stderr` and exits `2`.
- Add `src/cli/piped.rs` wiring Wave 2 (`resolve_config_path`, `load_config`), Wave 3 (`ingest_from_bytes` with Git timeout clamped to remaining deadline budget), and Wave 6 (`RenderEngine::with_builtins()`):
  - Surface `DEGRADED_CONFIG_BADGE` (`[!CFG]`) cleanly on line 1 of piped `statusLine` when config loading degrades, while keeping `--title` unadorned.
  - Enforce a 1 MiB `stdin` read cap and a 1,500ms hard wall-clock deadline via a dedicated worker thread (`mpsc::recv_timeout`), returning safe fallback output and exit code `0` on timeout, malformed/oversized input, invalid piped CLI flags, or unexpected panics.
  - Keep piped execution strictly isolated from `crate::tui` (no raw mode, alternate screen, mouse capture, or terminal queries).
- Update `tests/cli_stub.rs`, `tests/harness/mod.rs`, and `tests/replay_smoke.rs` (including deterministic golden snapshots under `tests/snapshots/replay_smoke/`) to verify live rendered ANSI `statusLine` and plain `--title` outputs, width bounds, and terminal-escape isolation.

## Capabilities

### New Capabilities
- `cli-routing-and-piped-render`: Unified CLI mode routing, TTY handling, live piped `statusLine` and `--title` rendering with `[!CFG]` Safe Config Recovery badge, 1,500ms execution deadline, 1 MiB stdin cap, and circuit-breaker-safe exit `0` safeguards.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-7-cli-entrypoint-and-modes/`.
- Depends on: Waves 1–6 (archived).
- Consumed by: `wave-7-phase-2-host-and-config-subcommands`, `wave-7-phase-3-preview-doctor-and-e2e-verification`, Wave 8 TUI entry wiring, and Antigravity CLI (`agy`).
