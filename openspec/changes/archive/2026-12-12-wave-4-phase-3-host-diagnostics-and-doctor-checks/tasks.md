# Tasks

## 1. Host Diagnostic Engine (`src/host/doctor.rs`)

- [x] 1.1 Implement `src/host/doctor.rs` with `DiagnosticSeverity` (`Ok`, `Warn`, `Error`), `HostDiagnostic`, `HostReport` (`has_errors()`, `has_warnings()`, `overall_severity()`), stable diagnostic code constants, and read-only `diagnose_host(settings_path, sidecar_path, env: &CommandEnv) -> HostReport` covering settings file/symlink/permission/JSON health, malformed sidecar warnings & displaced-snapshot availability, boolean `statusLine`/`title` misconfiguration detection, `statusLine` `padding`/`stack_with_default` field validation, hook ownership/enabled diagnostics, static leading-token command executability checks (absolute/relative paths and injectable `PATH` with Unix execute-bit checks under `#[cfg(unix)]` and Windows suffix checks), and 30-failure circuit-breaker recovery hints; add comprehensive unit tests covering every diagnostic category and verifying read-only non-mutation; verify with `cargo test host::doctor`

## 2. Public Facade & Cross-Cutting Integration Tests

- [x] 2.1 Wire `pub mod doctor;` and re-export all public diagnostic types and `diagnose_host` from `src/host/mod.rs`, verifying clean public ergonomics for Wave 7 CLI and Wave 8 TUI consumers via `cargo clippy --all-targets -- -D warnings`
- [x] 2.2 Add end-to-end integration tests in `tests/host_integration.rs` exercising full inspect → force-install over external hook → configure → toggle → diagnose (`Ok` / `Warn` / `Error` + circuit-breaker hints) → rotating backups (max 5, user `.bak` untouched) → uninstall & opt-in `restore_previous` workflows across symlinked and Unix mode-`0600` `settings.json` fixtures; verify with `cargo test --test host_integration`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, `openspec validate wave-4-phase-3-host-diagnostics-and-doctor-checks --strict`, and `openspec validate wave-4-host-integration-bridge --strict`

## Workflow follow-up

- Run independent higher-tier Step 2 verification before syncing `host-diagnostics-and-doctor-checks` and archiving `wave-4-phase-3-host-diagnostics-and-doctor-checks`.
- Because Phase 3 is the final phase of Wave 4, after archiving Phase 3 and marking Task 2.3 complete in `wave-4-host-integration-bridge/tasks.md`, validate, sync `host-integration-bridge`, and archive `wave-4-host-integration-bridge`.
