# Tasks

## 1. Schema, Palettes, and Share Parity

- [x] 1.1 Add `CapsuleFillMode` (`Auto` default, `On`, `Off` with `is_auto`/`as_str`) and `CapJoinMode` (`Standalone` default, `Chained` with `is_standalone`/`as_str`) to `src/config/schema.rs`, add `capsule_fill`/`cap_join` to `GlobalConfig` and `surface`/`surface_alt` to `ThemePalette` (updating `ThemePalette::is_empty()` and any struct literals across `src/` and `tests/`), and add unit + integration tests in `src/config/schema.rs` and `tests/config_schema.rs` verifying `schemaVersion: 1` round-tripping, default-key omission, and legacy deserialization defaults (`cargo test --lib config::schema && cargo test --test config_schema`).
- [x] 1.2 Populate polarity-appropriate elevated `surface` and `surface_alt` RGB tokens across all 16 built-in `ThemeKind::Color` palettes in `src/config/palettes.rs`, and extend `builtin_color_palettes_populate_all_required_tokens_categories_and_widgets` and `builtin_color_palettes_meet_polarity_wcag_contrast_and_distinctness` to verify `bg != surface != surface_alt`, `fg >= 4.5:1` contrast, and severity/widget accents `>= 3.0:1` contrast against both `surface` and `surface_alt` (`cargo test --lib config::palettes`).
- [x] 1.3 Propagate `capsule_fill` and `cap_join` through `VisualGlobals` (`From<&GlobalConfig>`, `Default`, `apply_layout_to`, omitting defaults in serde) in `src/config/presets.rs`, and add unit/integration tests verifying orthogonal `ThemeKind::Layout` + `ThemeKind::Color` composition preserves `surface`/`surface_alt`, `capsule_fill`, `cap_join`, and terminal preferences (`cargo test --lib config::presets && cargo test --test config_presets_and_transfer`).
- [x] 1.4 Verify and add tests in `src/config/theme_share.rs` and `tests/config_presets_and_transfer.rs` confirming lossless `.json` and `agyt1z:` round-tripping (and `list_presets` loading) of `capsule_fill`, `cap_join`, `palette.surface`, and `palette.surface_alt` for both `Compound` and `Color` themes (`cargo test --lib config::theme_share && cargo test --test config_presets_and_transfer`).
- [x] 1.5 Run full verification across the config suite, workspace tests, and strict clippy (`cargo test --lib config:: && cargo test --test config_schema --test config_presets_and_transfer && cargo test && cargo clippy --all-targets -- -D warnings`) and confirm zero errors or warnings.

## Workflow follow-up

- Run independent Step 2 verification and strict decision validation (`decisions.py validate --change epic-6-element-shapes-wave-1-phase-1-surface-schema-and-palettes --strict`).
- Sync delta specs, archive `epic-6-element-shapes-wave-1-phase-1-surface-schema-and-palettes`, sync decisions, and tick task `2.1` in `openspec/changes/epic-6-element-shapes-wave-1-surface-and-shape-engine/tasks.md`.
