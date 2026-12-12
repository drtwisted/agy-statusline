# Tasks

## 1. Wave 4 Phase Handoff Scaffolding

- [x] 1.1 Scaffold all 3 Wave 4 atomic Phase Implementation OpenSpec changes (`wave-4-phase-1-settings-path-and-atomic-io`, `wave-4-phase-2-hook-lifecycle-and-command-resolution`, `wave-4-phase-3-host-diagnostics-and-doctor-checks`) with proposal-only handoff `proposal.md` documents and verify all three appear in `openspec list --json`

## 2. Phase Planning and Execution Tracking

- [ ] 2.1 Plan, implement, verify, and archive `wave-4-phase-1-settings-path-and-atomic-io` (cross-platform `settings.json` & sidecar path resolution, symlink- and permission-preserving atomic JSON I/O, timestamped rotating backups keeping latest 5, and displaced-hook sidecar store) and verify with `cargo test --all-targets` and `cargo clippy --all-targets -- -D warnings`
- [ ] 2.2 Plan, implement, verify, and archive `wave-4-phase-2-hook-lifecycle-and-command-resolution` (cross-platform `Auto`/`BareName`/`AbsolutePath`/`Custom` command formatting + `--config` forwarding, leading-token ownership classification, independent `statusLine` & `title` inspect/install/configure/toggle/uninstall/restore-previous lifecycle with external-command guard and boolean auto-repair) and verify with `cargo test --all-targets` and `cargo clippy --all-targets -- -D warnings`
- [ ] 2.3 Plan, implement, verify, and archive `wave-4-phase-3-host-diagnostics-and-doctor-checks` (structured `HostReport`/`HostDiagnostic` checks covering JSON/symlink/permission health, boolean/malformed hook shapes, ownership/enabled status, executable verification, `statusLine` field sanity, circuit-breaker recovery hints, public `src/host/mod.rs` facade, and end-to-end integration tests) and verify with `cargo test --all-targets`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate wave-4-host-integration-bridge --strict`

## Workflow follow-up

- Execute Phases 1–3 sequentially via `executing-wave-phases` (`wave-4-phase-1-settings-path-and-atomic-io` -> `wave-4-phase-2-hook-lifecycle-and-command-resolution` -> `wave-4-phase-3-host-diagnostics-and-doctor-checks`).
- Once all 3 phase tasks above are checked off, sync `host-integration-bridge` to main specs and archive `wave-4-host-integration-bridge`.
