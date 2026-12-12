# Design

## Context

See [proposal.md](proposal.md) and parent Wave 4 [design.md](../wave-4-host-integration-bridge/design.md) (Decisions 1, 2, 4, 6).

Phase 1 builds the low-level filesystem foundation for `src/host/` before Phase 2 adds command resolution and hook lifecycle logic and Phase 3 adds `doctor` diagnostics. The crate enforces `#![deny(unsafe_code)]`, Rust 2024 edition, and has no external path/tempfile crates in `Cargo.toml`—all file I/O uses `std::fs` and `serde_json` directly, following the conventions established in `src/config/paths.rs` and `src/config/io.rs`.

## Goals / Non-Goals

**Goals:**
- Provide deterministic, cross-platform path resolution for `agy`'s `settings.json` and `agy-statusline`'s displaced-hook sidecar (`src/host/paths.rs`).
- Provide symlink- and permission-preserving atomic JSON object I/O with timestamped rotating sibling backups (`src/host/io.rs`).
- Provide atomic read/save/clear persistence for displaced raw JSON hook blocks (`src/host/sidecar.rs`).
- Keep every platform/environment/timestamp dependency injectable or cleanly scoped so all unit tests run in isolated temp directories without mutating process env or user home directories.

**Non-Goals:**
- Parsing or mutating `statusLine` / `title` hook semantics, shell quoting, or ownership classification (Phase 2).
- Diagnostic health checks (`HostReport` / `HostDiagnostic`) or public CLI/TUI facade ergonomics beyond Phase 1 exports (Phase 3).

## Decisions

### Decision 1: Injectable Path Resolution (`src/host/paths.rs`)
- **Choice:**
  - `resolve_host_settings_path(explicit_override: Option<&Path>) -> Result<PathBuf, HostPathError>` delegates to `resolve_host_settings_path_with_env(explicit_override, |k| std::env::var_os(k), cfg!(windows))`.
  - Precedence:
    1. `explicit_override`: if `Some(p)` and blank/whitespace-only → `Err(HostPathError::EmptyExplicitOverride)`, else `Ok(p.to_path_buf())`.
    2. `AGY_SETTINGS_PATH`: non-blank env var → `Ok(PathBuf::from(val))`.
    3. Platform default: `is_windows` → `%USERPROFILE%\.gemini\antigravity-cli\settings.json` (`HostPathError::MissingUserProfileDir` if absent/blank); Unix/macOS → `$HOME/.gemini/antigravity-cli/settings.json` (`HostPathError::MissingHomeDir` if absent/blank).
  - `displaced_hooks_sidecar_path(config_dir: &Path) -> PathBuf` returns `config_dir.join("host-displaced-hooks.json")`.
- **Rationale:** Matches `src/config/paths.rs` conventions and allows full Windows + Unix precedence testing on any host OS without touching global env vars.
- **Alternatives Considered:** Reading `std::env::var` directly in every function (flaky parallel tests when mutating env vars).

### Decision 2: Dedicated Host Atomic I/O with Permission Preservation (`src/host/io.rs`)
- **Choice:**
  - `resolve_symlink_target(path: &Path) -> Result<PathBuf, HostIoError>` follows symlinks up to `MAX_SYMLINK_DEPTH = 40`, resolving relative links against the symlink's parent directory and supporting dangling final targets while returning `HostIoError::SymlinkCycle` on loops.
  - `load_settings_document(path: &Path) -> Result<HostSettingsDocument, HostIoError>` resolves symlinks, reads the target if present (`exists: false` with empty `Map` on `NotFound`), parses strictly via `serde_json::from_slice::<Value>`, and requires `Value::Object(map)` (returning `HostIoError::ParseError` or `HostIoError::RootNotObject` without writing disk on failure). Also preserves `resolved_path` and `raw_bytes: Option<Vec<u8>>` for inspection/testing.
  - `write_settings_document(path: &Path, root: &Map<String, Value>) -> Result<HostWriteOutcome, HostIoError>`:
    1. Resolves symlinks to `real_target`.
    2. If `real_target` exists: reads existing metadata (`fs::metadata` for `Permissions`) and raw bytes, validates existing bytes parse as a JSON object (guarding against clobbering corrupt files even if caller bypassed `load_settings_document`), writes a sibling backup preserving permissions, and prunes old bridge backups beyond `MAX_HOST_BACKUPS = 5`.
    3. Serializes `Value::Object(root.clone())` with `serde_json::to_vec_pretty` + trailing `\n`.
    4. Writes to a unique sibling temp file (`<name>.tmp.<pid>.<seq>`), applies preserved `Permissions` (if target existed), calls `sync_all()`, closes handle, and atomically `fs::rename(&temp_path, &real_target)` (cleaning up the temp file on any error).
- **Rationale:** Guaranteeing pre-write validation, symlink preservation, permission preservation, and atomic rename inside one low-level layer ensures Phase 2 hook mutations inherit all safety guarantees automatically.
- **Alternatives Considered:** Reusing `src/config/io.rs` directly (its functions are private and tied to `Config` + Safe Config Recovery semantics, and it does not preserve file permissions).

### Decision 3: Deterministic Backup Naming & Bounded Rotation (`MAX_HOST_BACKUPS = 5`)
- **Choice:**
  - Backup filenames follow `<base_name>.agy-statusline.<unix_ts>.bak` (first write in that second) or `<base_name>.agy-statusline.<unix_ts>.<seq>.bak` (collision suffix `1`, `2`, ... for same-second writes).
  - Rotation scans only direct children of `real_target`'s parent directory matching the exact prefix `<base_name>.agy-statusline.` and suffix `.bak` with valid numeric `<unix_ts>` (and optional `.<seq>`), sorts by `(unix_ts, seq)` descending, and deletes entries after index 4 (`MAX_HOST_BACKUPS = 5`).
  - Provide an internal/testable helper accepting an explicit `unix_ts: u64` (or `SystemTime`) so same-second collision and rotation order tests are 100% deterministic without `sleep`.
- **Rationale:** Strict prefix/suffix/numeric parsing ensures user backups (`settings.json.bak`, `settings.json.manual.bak`) are never matched or pruned, and `(unix_ts, seq)` sorting avoids filesystem `mtime` granularity flakiness.
- **Alternatives Considered:** Sorting backups by file `mtime` (unreliable within 1-second resolution on some filesystems).

### Decision 4: Displaced-Hook Sidecar Store (`src/host/sidecar.rs`)
- **Choice:**
  - Define `SidecarHookSlot` (`StatusLine`, `Title`), `DisplacedHookSnapshot { displaced_at_unix: u64, original_block: Value }`, and `DisplacedHooksStore { schema_version: u32, status_line: Option<DisplacedHookSnapshot>, title: Option<DisplacedHookSnapshot> }` with camelCase JSON keys (`schemaVersion`, `statusLine`, `title`, `displacedAtUnix`, `originalBlock`).
  - Provide `load_displaced_hooks(sidecar_path: &Path)`, `save_displaced_hook(sidecar_path: &Path, slot: SidecarHookSlot, snapshot: DisplacedHookSnapshot)`, and `clear_displaced_hook(sidecar_path: &Path, slot: SidecarHookSlot)`.
  - Missing sidecar file loads as `DisplacedHooksStore::default()` (`schema_version: 1`, both slots `None`) without creating files. Saves use atomic sibling temp-file + `sync_all` + `rename` (creating parent dirs as needed, preserving permissions if file exists).
- **Rationale:** Cleanly isolates displaced custom user hook data outside `agy`'s `settings.json`, preserves exact raw JSON blocks (including custom keys on user hooks), and gives Phase 2 a tiny, zero-coupling API.
- **Alternatives Considered:** Storing displaced blocks in `agy`'s `settings.json` (rejected in Wave 4 Decision 4 to keep `agy`'s schema pure).

## Risks / Trade-offs

- **Windows atomic rename over existing file** → Standard Rust `fs::rename` replaces existing targets on POSIX; on Windows `MoveFileExW` replacement semantics can differ on older targets, though modern Rust std `fs::rename` uses `MOVEFILE_REPLACE_EXISTING`. Keep error reporting clear with path context and avoid any `unsafe` Win32 calls.
- **Permission tests on Windows vs. Unix** → Gate `0o600` POSIX mode-bit assertions under `#[cfg(unix)]`, while exercising all path, backup, symlink/non-symlink, and JSON preservation tests unconditionally on all platforms.
