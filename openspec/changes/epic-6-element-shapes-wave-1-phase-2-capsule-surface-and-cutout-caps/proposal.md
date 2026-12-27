# Proposal

## Why

Adding solid caps to widgets without per-widget `bg` currently leaves caps floating detached beside unbacked text, `globals.bg` smears onto inter-element separators (and loses to `use_theme_bg`), and directional start caps (`U+E0B0`, `U+E0B8`, `U+E0BC`) cannot invert into cutout ribbons or parallelograms. Phase 2 implements the pure cap-classification, capsule-mode surface resolution, separator gap isolation, inward cutout inversion, and Nerd Font Off degradation primitives in `src/render/caps.rs` and `src/render/style.rs`.

## What Changes

- **`src/render/caps.rs`**:
  - Add pure helpers: `is_solid_cap_glyph(char)`, `contains_solid_cap_glyph(&str)`, `is_inward_cutout_cap(&str, CapSide)`, `thin_divider_for_solid_cap(&str) -> &'static str`, and `cutout_fg_for_globals(&GlobalConfig) -> ColorSpec` (`outer_bar_bg -> palette.bg -> BasicColor::Black`).
  - Update `resolve_cap_style_for_fg` / `resolve_cap_for_slot` (preserving backward-compatible signatures or adding side-aware overloads exported cleanly from `src/render/mod.rs`) so inward cutout caps render inverted (`fg = cutout_fg, bg = widget.bg`) while outward caps pill-blend (`fg = widget.bg, bg = outer_bar_bg`) and explicit `start_cap_fg` / `end_cap_fg` overrides still win.
  - Ensure deterministic Nerd Font Off degradation for outward solid PUA caps, inward cutout solid PUA caps, and chained/thin PUA glyphs with zero `U+E000..=U+F8FF` codepoints.
- **`src/render/style.rs` & `src/render/pipeline.rs`**:
  - Add capsule-mode-aware background resolution (`resolve_element_bg` / capsule-mode context): when capsule mode is active, resolve element `bg` as `instance.bg -> inherited.bg -> globals.bg -> palette.surface (or surface_alt) -> Ansi256(237)` while scoping `resolve_separator_style` strictly to `outer_bar_bg(globals)`.
  - Preserve 100% legacy non-capped `globals.bg` behavior (keeping `high-contrast` and existing `tests/render_width_color_style.rs` assertions intact when capsule mode is inactive).
- **Tests (`src/render/caps.rs`, `src/render/style.rs`, `tests/render_width_color_style.rs`)**:
  - Verify outward pills, outline brackets under `auto` vs `on`, inward cutout ribbons/parallelograms under transparent and `use_theme_bg`, separator isolation, legacy `high-contrast` stability, and Nerd Font Off PUA-free output.

## Capabilities

### New Capabilities
- None (implements the pure style and cap-geometry subset of `element-surface-and-shape-engine`).

### Modified Capabilities
- `element-caps-and-center-mode`: Update auto pill-blend cap coloring for automatic inward cutout inversion and Nerd Font Off PUA degradation.

## Impact

- **Parent Wave**: `openspec/changes/epic-6-element-shapes-wave-1-surface-and-shape-engine/`
- **Depends on**: `epic-6-element-shapes-wave-1-phase-1-surface-schema-and-palettes`
- **Downstream consumers**: `epic-6-element-shapes-wave-1-phase-3-chained-powerline-and-center-mode`, Wave 2, Wave 3
- **Verification**: `cargo test --lib render::caps --lib render::style`, `cargo test --test render_width_color_style`, `cargo clippy --all-targets -- -D warnings`
