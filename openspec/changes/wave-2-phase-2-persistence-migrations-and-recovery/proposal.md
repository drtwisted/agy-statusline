# Proposal

## Why

Because Antigravity CLI disables a custom status line after 30 consecutive non-zero exits, loading, migrating, and persisting `settings.json` must be completely panic-free, non-destructive on corrupt input, and safe across symlinked dotfiles repositories and platforms.

## What Changes

- Implement cross-platform path resolution in `src/config/paths.rs`:
  - Deterministic precedence: explicit `--config <path>` override > `AGY_STATUSLINE_CONFIG` env var > `$XDG_CONFIG_HOME/agy-statusline/settings.json` > platform fallback (`~/.config/agy-statusline/settings.json` on macOS/Linux; `%APPDATA%\agy-statusline\settings.json` on Windows), plus helper to resolve the sibling `<config-dir>/presets/` directory.
- Implement versioned schema migrations in `src/config/migrate.rs`:
  - Detect unversioned/legacy `v0` payloads and run sequential migrations up to `CURRENT_SCHEMA_VERSION (1)`, writing a pre-migration backup (`settings.json.v<old>.bak` or timestamped sibling) before persisting migrated JSON.
  - Reject unsupported future versions (`schemaVersion > 1`) cleanly into degraded mode without mutating disk.
- Implement symlink-preserving atomic persistence and Safe Config Recovery (`F8`) in `src/config/io.rs` and re-export from `src/config/mod.rs`:
  - `load_config` returning `ConfigLoadResult { config, path, status }` with `ConfigStatus::{Healthy, DefaultNewFile, Migrated, Degraded(ConfigDiagnostic)}`.
  - Degraded mode preserves broken disk files untouched, falls back to in-memory `Config::default()`, exposes the ASCII-safe `"[!CFG]"` piped `statusLine` warning indicator constant (keeping `--title` clean), and marks `requires_overwrite_confirmation = true`.
  - `save_config` resolves symlink chains (bounded against cycles, supporting dangling symlinks) to their real destination, writes to a sibling temporary file + `sync_all()` + atomic rename, guards against accidental overwrite of degraded files unless explicitly confirmed, and writes a `.corrupt.<timestamp>.bak` backup before any confirmed overwrite.
- Add thorough unit and integration tests covering path precedence, v0→v1 migration with backup, unsupported future version rejection, symlink preservation, malformed JSON non-destructive recovery, and confirmed-overwrite `.corrupt.<timestamp>.bak` backups.

## Capabilities

### New Capabilities
- `config-persistence-migrations-and-recovery`: Cross-platform config path resolution, backed-up schema migrations, symlink-preserving atomic saves, and Safe Config Recovery (`F8`).

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-2-configuration-system/`.
- Depends on: `wave-2-phase-1-config-schema-and-defaults`.
- Consumed by: `wave-2-phase-3-presets-and-import-export`, Wave 6 (piped `[!CFG]` badge rendering), Wave 7 (`--config`, `doctor`, zero-crash load), and Wave 8 (TUI load/save + corrupt-config confirmation banner).
