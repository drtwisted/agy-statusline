# Tasks

## 1. Wave 7 Phase Handoff Scaffolding

- [x] 1.1 Scaffold all 3 atomic Wave 7 phase handoff OpenSpec changes (`wave-7-phase-1-cli-routing-piped-render-and-safeguards`, `wave-7-phase-2-host-and-config-subcommands`, and `wave-7-phase-3-preview-doctor-and-e2e-verification`) as proposal-only handoffs and verify they appear in `openspec list --json`

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Complete `wave-7-phase-1-cli-routing-piped-render-and-safeguards` (implement `clap` CLI surface with global `--config`, `--title`, and subcommand routing; TTY/mode precedence including non-TTY `stdout` guard; live piped `statusLine` and `--title` rendering in `src/cli/piped.rs` with `[!CFG]` line-1 degraded badge on `statusLine` only; 1,500ms hard wall-clock deadline worker, 1 MiB `stdin` read cap, remaining-budget Git timeout clamping, and panic unwind safeguard; and update `tests/cli_stub.rs` and `tests/replay_smoke.rs` snapshots for live output); verify with `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate wave-7-phase-1-cli-routing-piped-render-and-safeguards --strict`
- [ ] 2.2 Complete `wave-7-phase-2-host-and-config-subcommands` (`Depends on: wave-7-phase-1-cli-routing-piped-render-and-safeguards`; implement `src/cli/host_cmd.rs` for `install` and `uninstall` wired to Wave 4 with `--status-line`/`--title`/`--all`, `--force`, `--padding`, `--stack-with-default`, `--command-strategy`, `--forward-config`, `--restore-previous`, and `--agy-settings`; implement `src/cli/transfer_cmd.rs` for `export` and `import` wired to Wave 2 with `--output`, `--merge`, `--allow-custom-commands`, and `--overwrite-corrupt`; and add CLI integration tests); verify with `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate wave-7-phase-2-host-and-config-subcommands --strict`
- [ ] 2.3 Complete `wave-7-phase-3-preview-doctor-and-e2e-verification` (`Depends on: wave-7-phase-1-cli-routing-piped-render-and-safeguards`, `wave-7-phase-2-host-and-config-subcommands`; implement `src/cli/preview.rs` with `--scenario`/`--payload`/`--stdin`, `--width`, `--title`, `--preset`, and `--plain`; implement strictly read-only `src/cli/doctor.rs` with `Host`, `Config`, `Environment`, and `Render Timing` sections in human `[OK]/[WARN]/[ERR]` and `--json` formats; add end-to-end binary CLI integration tests in `tests/cli_e2e.rs`; and verify `<20ms` p95 warm cold-start latency via `scripts/bench-cold-start.sh`); verify with `cargo test`, `cargo clippy --all-targets -- -D warnings`, `scripts/bench-cold-start.sh`, and `openspec validate wave-7-phase-3-preview-doctor-and-e2e-verification --strict`

## Workflow follow-up

- Execute each generated `wave-7-phase-<P>-<slug>` change sequentially in dependency order via `apply-wave` (Phase 1 -> Phase 2 -> Phase 3).
- Once all 3 phases are checked off, validate `wave-7-cli-entrypoint-and-modes --strict`, sync `cli-entrypoint-and-modes` to `openspec/specs/cli-entrypoint-and-modes/spec.md`, archive `wave-7-cli-entrypoint-and-modes`, and run `decisions.py sync --change wave-7-cli-entrypoint-and-modes`.
