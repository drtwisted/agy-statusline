# Tasks

## 1. Wave 2 Phase Handoff Scaffolding

- [x] 1.1 Scaffold all 3 atomic Wave 2 Phase Implementation OpenSpec changes (`wave-2-phase-1-config-schema-and-defaults`, `wave-2-phase-2-persistence-migrations-and-recovery`, `wave-2-phase-3-presets-and-import-export`) with handoff `proposal.md` documents and verify they appear cleanly in `openspec list --json`

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Plan and implement `wave-2-phase-1-config-schema-and-defaults` (versioned `schemaVersion: 1` Rust schema in `src/config/schema.rs`, canonical `widget_ids` constants, styling/merge/number-format/hide-rule/global/title types, lossless v2 `extra` fields, and zero-config default config); verify with `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `openspec validate wave-2-phase-1-config-schema-and-defaults --strict`
- [x] 2.2 Plan and implement `wave-2-phase-2-persistence-migrations-and-recovery` (Depends on: `wave-2-phase-1-config-schema-and-defaults`; cross-platform config path resolver, versioned migrations with pre-migration backups, symlink-preserving atomic saves, and Safe Config Recovery `F8` with `[!CFG]` piped warning contract and `.corrupt.<timestamp>.bak` safety backups); verify with `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `openspec validate wave-2-phase-2-persistence-migrations-and-recovery --strict`
- [ ] 2.3 Plan and implement `wave-2-phase-3-presets-and-import-export` (Depends on: `wave-2-phase-1-config-schema-and-defaults`, `wave-2-phase-2-persistence-migrations-and-recovery`; 6 embedded built-in presets including `nerd-font`, fault-tolerant `<config-dir>/presets/*.json` scanner, `apply_preset` preserving `title` by default with user-facing notice, portable JSON export, Replace vs. RFC 7396 Merge import `F6`, and `D4` pre-import safety hook); verify with `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `openspec validate wave-2-phase-3-presets-and-import-export --strict`

## Workflow follow-up

- Execute `wave-2-phase-1-config-schema-and-defaults`, `wave-2-phase-2-persistence-migrations-and-recovery`, and `wave-2-phase-3-presets-and-import-export` sequentially via `executing-wave-phases` and archive each upon completion.
- Sync `configuration-system` specs to `openspec/specs/` and archive `wave-2-configuration-system` once all 3 phases are complete.
