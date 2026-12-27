# Proposal

## Why

Phase 3 wires the Wave 1 capsule-mode surface resolution, inward cutout cap styling, and `CapJoinMode::Chained` Powerline transitions into the multi-line layout engine (`src/render/layout.rs`), ensuring standalone capsules, single-symbol cutout ribbons/parallelograms, and seamless alternating Powerline runs all compose cleanly with `MergeMode`, `CenterMode` (`literal` / `mirror`), `edit_mode`, Stage 2/3 width truncation, `WidgetHitSpan` monotonicity, and Nerd Font Off parity.

## What Changes

- **`src/render/layout.rs` & `src/render/pipeline.rs`**:
  - Compute per-capsule fill activation (`CapsuleFillMode::On`, `CapJoinMode::Chained`, or `CapsuleFillMode::Auto` when the widget/merged-capsule carries any solid cap glyph) and pass capsule-mode context into widget base/span style and separator style resolution so separators never carry `globals.bg` or `palette.surface` bleed.
  - Implement `CapJoinMode::Chained` contiguous run grouping (broken by `FlexSpacer`, `EditGhost`, or explicit `separator` widget):
    - Alternate `palette.surface` / `palette.surface_alt` (or `Ansi256(237)` / `Ansi256(239)` fallback) across uncolored segments in each chained run.
    - Suppress `default_separator` and inner touching caps inside a chained run, emitting a single boundary transition run owned by the left segment's `WidgetHitSpan`: solid `fg = left.bg, bg = right.bg` (or directional inverse for left-pointing glyphs) when `left.bg != right.bg`, or the matching thin Powerline divider on `left.bg` when `left.bg == right.bg`.
    - Keep outer left/right edge caps on the first/last segment of each chained run and preserve `MergeMode` outer capsules.
  - Re-evaluate inward cutout orientation and chained boundary direction after `apply_center_mode_caps` swaps/mirrors right-half capsules under `CenterMode::Literal` and `CenterMode::Mirror`.
  - Guarantee deterministic Nerd Font Off PUA-free degradation (zero `U+E000..=U+F8FF`), Stage 2/3 `display_width <= max_width` bounds, and contiguous monotonic `WidgetHitSpan` ranges.
- **Tests (`src/render/layout.rs`, `tests/render_multiline_layout.rs` or existing layout integration tests)**:
  - Cover standalone solid pills (transparent & `use_theme_bg`), single-symbol cutout ribbons/parallelograms, `capsule_fill: off/auto/on`, chained alternating runs, equal-bg thin dividers, `MergeMode` inside chained runs, `center_mode: literal/mirror`, `edit_mode` ghost/flex boundaries, narrow-terminal truncation, and Nerd Font Off PUA-free output.

## Capabilities

### New Capabilities
- `element-surface-and-shape-engine`: Complete end-to-end layout-engine realization of capsule surfaces, cutout ribbons, and seamless chained Powerline transitions.

### Modified Capabilities
- `element-caps-and-center-mode`: Integrate cutout inversion, chained boundaries, and Nerd Font Off parity with `center_mode` and `MergeMode` outer capsules.

## Impact

- **Parent Wave**: `openspec/changes/epic-6-element-shapes-wave-1-surface-and-shape-engine/`
- **Depends on**: `epic-6-element-shapes-wave-1-phase-1-surface-schema-and-palettes`, `epic-6-element-shapes-wave-1-phase-2-capsule-surface-and-cutout-caps`
- **Downstream consumers**: `epic-6-element-shapes-wave-2-cap-presets-and-cli`, `epic-6-element-shapes-wave-3-tui-cap-style-ux`
- **Verification**: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `openspec validate --specs --strict --report findings`
