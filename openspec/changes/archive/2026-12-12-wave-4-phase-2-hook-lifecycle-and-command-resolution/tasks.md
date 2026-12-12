# Tasks

## 1. Cross-Platform Command Resolution, Shell Quoting & Ownership Classification

- [x] 1.1 Implement `src/host/command.rs` with `CommandStrategy` (`Auto`, `BareName`, `AbsolutePath(PathBuf)`, `Custom(String)`), `CommandFormatOptions`, `CommandEnv` (injectable `PATH`, `current_exe`, `is_windows`, plus `from_process()`), `CommandFormatError`, `format_hook_command` (supporting `--title` and quoted `--config <path>`, rejecting unexpanded `~` and empty custom commands), `parse_leading_executable_token`, and `is_agy_statusline_command` (basename-only check, never substring matching); add unit tests covering `Auto` on-PATH vs off-PATH, POSIX single-quote and Windows double-quote escaping, `--config` forwarding, tilde/blank rejection, quoted executable token parsing, and wrapper non-ownership; verify with `cargo test host::command`

## 2. Independent Hook Lifecycle, Conflict Guards & Sidecar Restore

- [x] 2.1 Implement `src/host/hooks.rs` with `HookKind` (`StatusLine`, `Title`), `StatusLineOptions`, `TitleOptions`, `StatusLinePatch`, `InstalledHook`, `HookState` (`NotInstalled`, `Installed`, `InstalledDisabled`, `ExternalCommand`, `InvalidShape`), `HookInspection`, `HostHooksInspection`, `InstallHookRequest`, `UninstallHookRequest`, `HookMutationOutcome`, `HookError`, and lifecycle functions `inspect_hooks`, `install_hook`, `configure_status_line`, `toggle_hook`, and `uninstall_hook` built on Phase 1's `io` and `sidecar` modules (guaranteeing structured command objects only, never boolean hook values, auto-repairing command-less invalid shapes without `force`, guarding `ExternalCommand` and command-bearing invalid objects with `force`, snapshotting displaced raw JSON blocks in the sidecar before mutating `settings.json`, cleanly deleting owned hooks on default uninstall, and restoring displaced blocks + clearing the sidecar slot on `restore_previous: true` with `NoDisplacedHookToRestore` guard); add comprehensive unit tests covering independent `statusLine`/`title` lifecycle, option preservation across toggles, boolean auto-repair, external-command conflict guards, forced install + sidecar snapshot + opt-in restore, and missing-snapshot restore error; verify with `cargo test host::hooks`

## 3. Module Wiring & Quality Gates

- [x] 3.1 Wire `command` and `hooks` modules and public re-exports in `src/host/mod.rs` and run full quality verification (`cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `openspec validate wave-4-phase-2-hook-lifecycle-and-command-resolution --strict`)

## Workflow follow-up

- Run independent higher-tier Step 2 verification before syncing `host-hook-lifecycle-and-command-resolution` and archiving `wave-4-phase-2-hook-lifecycle-and-command-resolution`.
