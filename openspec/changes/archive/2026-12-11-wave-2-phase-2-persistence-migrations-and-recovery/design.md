# Design

## Context

See `proposal.md` for motivation and parent design context in `openspec/changes/wave-2-configuration-system/design.md`.

Phase 1 delivered the pure, I/O-free `src/config/schema.rs` types (`Config`, `CURRENT_SCHEMA_VERSION = 1`, `LineConfig`, etc.). Phase 2 adds filesystem path resolution, schema version migrations, symlink-preserving atomic saves, and Safe Config Recovery (`F8`) using pure Rust stdlib + `serde_json` (`unsafe_code = "deny"`, zero new crate dependencies).

## Goals / Non-Goals

**Goals:**
- Resolve config & presets paths deterministically across Unix/macOS/Windows without mutating process-global environment variables during tests.
- Inspect raw JSON `schemaVersion` prior to typed deserialization so v0/legacy migrations and unsupported-future-version checks are lossless and non-destructive.
- Preserve dotfiles symlinks (including relative and dangling symlinks) via bounded symlink-chain resolution and sibling temp-file atomic rename.
- Guarantee zero silent overwrites of corrupt/unsupported files on load or unconfirmed save, exposing structured diagnostics and `DEGRADED_CONFIG_BADGE = "[!CFG]"`.

**Non-Goals:**
- Built-in/user presets loading (`<config-dir>/presets/*.json`) or `apply_preset` (Phase 3).
- Portable export and Replace/Merge import (`F6`) (Phase 3).
- CLI argument parsing or terminal rendering of `[!CFG]` (Waves 6–7).

## Decisions

### Decision 1: Three Focused Modules Under `src/config/`
- **Choice:** Split Phase 2 into:
  - `src/config/paths.rs` — `resolve_config_path`, `resolve_config_path_with_env`, `presets_dir_for_config`, `PathResolutionError`.
  - `src/config/migrate.rs` — `migrate_raw_value(Value) -> Result<MigrationOutcome, MigrationError>`, supporting `v0`/missing `schemaVersion` → `v1` (converting legacy `lines: [[...]]` arrays of widget arrays into `lines: [{ "widgets": [...] }]` objects while preserving all other fields) and rejecting `schemaVersion > CURRENT_SCHEMA_VERSION` or invalid non-integer/negative values.
  - `src/config/io.rs` — `DEGRADED_CONFIG_BADGE = "[!CFG]"`, `ConfigLoadResult`, `ConfigStatus`, `ConfigDiagnostic`, `ConfigDiagnosticKind`, `SaveOptions`, `SaveOutcome`, `SaveError`, `load_config`, `save_config`, symlink resolution, and backup helpers.
  - Re-export public API cleanly from `src/config/mod.rs`.
- **Rationale:** Each concern (path rules, raw JSON migration, atomic file I/O & recovery) is small, cohesive, and independently testable; Phase 3 can reuse `migrate_raw_value` and `presets_dir_for_config` directly without duplicating logic.
- **Alternative Considered:** One monolithic `io.rs`. Rejected because Phase 3 imports `migrate_raw_value` and `presets_dir_for_config` directly.

### Decision 2: Pure Injectable Environment Lookup for Path Resolution
- **Choice:** Implement `resolve_config_path_with_env(cli_override: Option<&Path>, env_get: impl Fn(&str) -> Option<OsString>, is_windows: bool) -> Result<PathBuf, PathResolutionError>`, with `resolve_config_path(cli_override: Option<&Path>)` calling `std::env::var_os` and `cfg!(windows)`. Treat empty/whitespace-only env vars as unset.
- **Rationale:** Allows comprehensive unit testing of Unix, macOS, and Windows precedence paths in parallel under `cargo test` without unsafe `std::env::set_var` (which is `unsafe` in Rust 2024 and forbidden under `unsafe_code = "deny"`!).
- **Alternative Considered:** Calling `std::env::set_var` in tests. Impossible under Rust edition 2024 + `unsafe_code = "deny"` and racy in parallel tests.

### Decision 3: Bounded Symlink Chain Resolution & Atomic Sibling Rename
- **Choice:**
  - `resolve_symlink_target(path: &Path) -> io::Result<PathBuf>` walks `fs::symlink_metadata` / `fs::read_link` up to `MAX_SYMLINK_DEPTH = 40` hops:
    - If `symlink_metadata` returns `NotFound`, the current path is the real target (supports brand-new files and dangling symlinks!).
    - If it's a symlink, read link target; if relative, join onto the current symlink's parent directory; continue loop.
    - If loop exceeds 40 hops, return `io::Error::new(ErrorKind::InvalidInput, "symlink resolution exceeded max depth")`.
  - Atomic write to real target:
    - Ensure real target's parent directory exists (`fs::create_dir_all`).
    - Create unique temp file in that parent directory using `OpenOptions::new().write(true).create_new(true)` with `<file>.tmp.<pid>.<atomic_counter>`.
    - Write pretty-printed JSON (`serde_json::to_vec_pretty` + trailing `\n`), call `sync_all()`, drop file handle, and `fs::rename(&temp_path, &real_target)`. Clean up `temp_path` on any error.
- **Rationale:** Works across macOS, Linux, and Windows (`fs::rename` replaces destination atomically on Unix; on Windows we handle existing destination cleanly if rename returns `AlreadyExists`/`PermissionDenied` if needed, though Rust std `fs::rename` uses `MoveFileExW` with `MOVEFILE_REPLACE_EXISTING` on Windows!). Preserves dotfiles symlinks cleanly and avoids external `tempfile` dependency.
- **Alternative Considered:** Adding `tempfile` crate. Unnecessary for a 25-line pure-stdlib helper and keeps the dependency graph minimal.

### Decision 4: Backup Naming & Non-Destructive Recovery Semantics
- **Choice:**
  - **Pre-migration backup:** Given real target `<dir>/<name>`, prefer `<dir>/<name>.v<old>.bak`; if that already exists, append Unix epoch seconds (and counter if still colliding): `<dir>/<name>.v<old>.<ts>.bak`. Create the backup BEFORE atomically replacing the target with migrated JSON. If creating the backup or persisting the migrated file fails (e.g., read-only directory), leave the original file untouched and return the migrated in-memory `Config` or degraded diagnostic without panicking — specifically, if backup/persist fails during load, return `ConfigStatus::Degraded` with the I/O error diagnostic while leaving the original file completely unmodified so the user knows migration could not be persisted.
  - **Corrupt-config overwrite guard in `save_config`:** Inspect the resolved target before saving. If it exists and reading/migrating/parsing it fails (corrupt JSON, invalid schema, unsupported future version, or unreadable), require `SaveOptions { allow_overwrite_corrupt: true }`; otherwise return `Err(SaveError::OverwriteConfirmationRequired(diagnostic))`. When confirmed, copy the existing target bytes to `<dir>/<name>.corrupt.<unix_ts>.bak` (disambiguated with a counter if colliding) BEFORE atomically saving the new config, returning `SaveOutcome { path, backup_path: Some(corrupt_backup) }`.
- **Rationale:** Guarantees that neither background piped loads nor accidental saves can silently destroy a user's hand-edited or newer-version `settings.json`.

## Risks / Trade-offs

- **Windows symlink creation requires elevated privileges in some CI environments** -> Gate symlink-creation tests with `#[cfg(unix)]` (or gracefully handle Windows privilege errors) while testing the symlink-resolution algorithm and path precedence on all platforms.
- **Read-only permission tests when running as root in some containers** -> Keep permission-denied tests resilient or test corrupt/invalid JSON and directory-as-file I/O error cases that work identically for root and non-root users.
