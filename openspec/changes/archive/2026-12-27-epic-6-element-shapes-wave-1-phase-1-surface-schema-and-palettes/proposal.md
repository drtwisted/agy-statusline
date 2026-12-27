# Proposal

## Why

Before the rendering engine can fill capped element bodies automatically or chain alternating Powerline segments, the configuration schema, all 16 built-in Color palettes, `VisualGlobals`, and the portable `agyt1z:` theme share codec must carry `ThemePalette.surface`, `ThemePalette.surface_alt`, `CapsuleFillMode` (`auto | on | off`), and `CapJoinMode` (`standalone | chained`) under `schemaVersion: 1`.

## What Changes

- **`src/config/schema.rs` & `src/config/mod.rs`**:
  - Add `CapsuleFillMode` (`Auto` default, `On`, `Off`) and `CapJoinMode` (`Standalone` default, `Chained`) enums with `snake_case` serde and `is_default` skip predicates.
  - Add `capsule_fill` and `cap_join` to `GlobalConfig`, and `surface: Option<ColorSpec>` / `surface_alt: Option<ColorSpec>` to `ThemePalette` (updating `ThemePalette::is_empty()`).
- **`src/config/palettes.rs`**:
  - Populate distinct, polarity-appropriate elevated `surface` and `surface_alt` tokens across all 16 built-in `ThemeKind::Color` palettes.
  - Extend `builtin_color_palettes_meet_polarity_wcag_contrast_and_distinctness` to verify `bg != surface != surface_alt`, `fg >= 4.5:1` contrast, and severity/widget accents `>= 3.0:1` contrast against both `surface` and `surface_alt`.
- **`src/config/presets.rs` & `src/config/theme_share.rs`**:
  - Propagate `capsule_fill` and `cap_join` through `VisualGlobals` (updating `apply_layout_to`, `From<&GlobalConfig>`, and `Default`).
  - Add unit and integration tests verifying `schemaVersion: 1` serialization, legacy deserialization defaults, orthogonal `ThemeKind::Layout` + `ThemeKind::Color` composition, and `.json` / `agyt1z:` round-tripping in `tests/config_schema.rs` and `tests/config_presets_and_transfer.rs`.

## Capabilities

### New Capabilities
- None (implements the schema, palette, and share-parity subset of `element-surface-and-shape-engine`).

### Modified Capabilities
- `theme-palettes-and-nerd-font`: Add `ThemePalette.surface` / `surface_alt` and `VisualGlobals` propagation of `capsule_fill` and `cap_join`.
- `element-caps-and-center-mode`: Add `capsule_fill` and `cap_join` to `GlobalConfig` / `VisualGlobals` schema.
- `theme-export-import-sharing`: Guarantee lossless `.json` and `agyt1z:` round-trip of `capsule_fill`, `cap_join`, `surface`, and `surface_alt`.

## Impact

- **Parent Wave**: `openspec/changes/epic-6-element-shapes-wave-1-surface-and-shape-engine/`
- **Depends on**: None (first phase of Wave 1)
- **Downstream consumers**: `epic-6-element-shapes-wave-1-phase-2-capsule-surface-and-cutout-caps`, `epic-6-element-shapes-wave-1-phase-3-chained-powerline-and-center-mode`, Wave 2, Wave 3
- **Verification**: `cargo test --lib config::`, `cargo test --test config_schema --test config_presets_and_transfer`, `cargo clippy --all-targets -- -D warnings`
