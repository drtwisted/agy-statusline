# Tasks

## 1. Cross-Platform Path Resolution

- [x] 1.1 Create `src/config/paths.rs` implementing `resolve_config_path`, `resolve_config_path_with_env`, `presets_dir_for_config`, and `PathResolutionError` with precedence `--config` > `AGY_STATUSLINE_CONFIG` > `XDG_CONFIG_HOME` > platform fallback (Unix `~/.config` / Windows `%APPDATA%`), and verify all precedence and edge cases with unit tests via `cargo test config::paths`

## 2. Schema Version Migrations

- [x] 2.1 Create `src/config/migrate.rs` implementing raw-JSON `migrate_raw_value` (`v0`/missing `schemaVersion` → `v1`, normalizing legacy `lines: [[...]]` arrays into `LineConfig` objects while preserving unknown fields, and rejecting `schemaVersion > 1` or invalid version types), and verify migration and rejection cases with unit tests via `cargo test config::migrate`

## 3. Atomic Persistence and Safe Config Recovery

- [x] 3.1 Create `src/config/io.rs` and re-export `paths`, `migrate`, and `io` from `src/config/mod.rs`, implementing `DEGRADED_CONFIG_BADGE` (`"[!CFG]"`), `load_config` (healthy, default new file, migrated with pre-migration backup, and non-destructive degraded recovery), bounded symlink-chain resolution (existing, relative, dangling, and cycle-guarded), atomic sibling temp-file rename, and `save_config` with corrupt-file overwrite guard + `.corrupt.<timestamp>.bak` backup; verify with unit and integration tests (`tests/config_persistence.rs`) via `cargo test --all-targets`

## 4. Quality and OpenSpec Verification

- [x] 4.1 Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `openspec validate wave-2-phase-2-persistence-migrations-and-recovery --strict` and confirm zero errors or warnings
