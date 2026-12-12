# Tasks

## 1. Cross-Platform Host Path Resolution

- [x] 1.1 Implement `src/host/paths.rs` with `HostPathError`, `resolve_host_settings_path`, injectable `resolve_host_settings_path_with_env` (precedence: explicit non-blank override → `AGY_SETTINGS_PATH` → Unix `$HOME/.gemini/antigravity-cli/settings.json` / Windows `%USERPROFILE%\.gemini\antigravity-cli\settings.json`), and `displaced_hooks_sidecar_path(config_dir)` plus unit tests covering precedence, blank overrides, missing home/userprofile, and Windows/Unix defaults; verify with `cargo test host::paths`

## 2. Symlink- & Permission-Preserving Atomic Host JSON I/O and Backup Rotation

- [x] 2.1 Implement `src/host/io.rs` with `HostIoError`, `HostSettingsDocument`, `HostWriteOutcome`, bounded `resolve_symlink_target` (`MAX_SYMLINK_DEPTH = 40`, relative & dangling symlinks, cycle guard), strict `load_settings_document` (missing file as absent without writing; malformed JSON or non-object root returns typed error without touching disk), permission-preserving atomic `write_settings_document` (preserving unrelated JSON keys verbatim and copying existing target `fs::Permissions`), and timestamped sibling backup creation (`<filename>.agy-statusline.<unix_ts>[.<seq>].bak`) with bounded rotation keeping the latest 5 bridge backups without touching user backups; add unit tests covering symlinks, Unix `0600` permission preservation, malformed JSON non-mutation, unrelated-key preservation, same-second backup collisions, and 7-write rotation; verify with `cargo test host::io`

## 3. Displaced-Hook Sidecar Store & Module Wiring

- [x] 3.1 Implement `src/host/sidecar.rs` with `SidecarHookSlot`, `DisplacedHookSnapshot`, `DisplacedHooksStore`, `load_displaced_hooks`, `save_displaced_hook`, and `clear_displaced_hook` using atomic replacement and camelCase JSON fields (`schemaVersion`, `statusLine`, `title`, `displacedAtUnix`, `originalBlock`), treating missing files as empty without creating files; add unit tests covering independent `statusLine`/`title` save/clear cycles, raw JSON preservation, and missing-file reads; verify with `cargo test host::sidecar`
- [x] 3.2 Wire `paths`, `io`, and `sidecar` modules and public re-exports in `src/host/mod.rs` and run full quality verification (`cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `openspec validate wave-4-phase-1-settings-path-and-atomic-io --strict`)

## Workflow follow-up

- Run independent higher-tier Step 2 verification before syncing `host-settings-path-and-atomic-io` and archiving `wave-4-phase-1-settings-path-and-atomic-io`.
