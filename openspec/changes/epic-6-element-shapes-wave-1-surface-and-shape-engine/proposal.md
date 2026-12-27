# Proposal

## Why

Adding solid caps (`start_cap` / `end_cap`) to an existing layout currently produces floating symbols beside transparent text because `ThemePalette` lacks an elevated `surface` fill token, `globals.bg` smears across inter-element separators and is overridden by `use_theme_bg`, and `render/caps.rs` only supports outward `fg = widget.bg, bg = outer_bar_bg` blending—preventing single-symbol inward cutout shapes (ribbons/parallelograms) and seamless chained Powerline transitions. Wave 1 establishes the schema, palette, and rendering engine foundation so every capped element forms a complete, contrast-verified shape automatically while preserving explicit opt-in/opt-out control.

## What Changes

- **Schema & Palette Surface**:
  - Add optional `surface: Option<ColorSpec>` to `ThemePalette` and populate contrast-verified elevated `surface` tokens across all 16 built-in Color palettes in `src/config/palettes.rs`.
  - Add `capsule_fill: CapsuleFillMode` (`auto` default, `on`, `off`) and any required cap-geometry / chained-transition controls to `GlobalConfig` and `VisualGlobals` under `schemaVersion: 1`, ensuring lossless `.json` and `agyt1z:` share round-tripping.
- **Background & Separator Separation**:
  - Separate `outer_bar_bg` (bar canvas + inter-element gaps/separators) from element body surface resolution (`instance.bg` -> `inherited.bg` -> explicit global element surface -> `palette.surface` -> neutral fallback) so element backgrounds never bleed onto inter-pill separators and remain effective when `use_theme_bg: true`.
- **Pair, Single-Symbol Cutout, & Chained Powerline Rendering**:
  - Support outward paired caps, single-symbol inward cutout inversion (`fg = outer_bar_bg, bg = widget.bg`) for ribbons and parallelograms, single-sided accents on filled bodies, and seamless chained Powerline transitions (`fg = left.bg, bg = right.bg`) between touching filled segments.
  - Maintain deterministic `center_mode` (`literal` / `mirror`) reflection, `WidgetHitSpan` monotonicity, and Nerd Font Off PUA-free degradation (zero `U+E000..=U+F8FF`).
- **Handoff Output**: Tier 2 investigation will produce `specs/`, `design.md`, `tasks.md`, and proposal-only Tier 3 phase handoffs named `epic-6-element-shapes-wave-1-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `element-surface-and-shape-engine`: Schema, `ThemePalette.surface`, `CapsuleFillMode`, clean bar-vs-element background precedence, inward cutout cap inversion, seamless chained Powerline transitions, and Nerd Font Off degradation contracts.

### Modified Capabilities
- `theme-palettes-and-nerd-font`: Add `ThemePalette.surface` and `VisualGlobals` propagation for capsule fill / shape fields.
- `element-caps-and-center-mode`: Extend cap style resolution for auto capsule surface, inward cutout inversion, chained Powerline transitions, and separator gap isolation.
- `theme-export-import-sharing`: Guarantee lossless `agyt1z:` and `.json` round-tripping of new `ThemePalette` and `VisualGlobals` fields.

## Impact

- **Parent Epic**: `openspec/changes/epic-6-element-shapes/`
- **Depends on**: None (first unblocked wave in `epic-6-element-shapes`)
- **Consumed by**: `epic-6-element-shapes-wave-2-cap-presets-and-cli`, `epic-6-element-shapes-wave-3-tui-cap-style-ux`
- **Primary modules**: `src/config/schema.rs`, `src/config/palettes.rs`, `src/config/presets.rs` (`VisualGlobals`), `src/config/theme_share.rs`, `src/render/style.rs`, `src/render/caps.rs`, `src/render/layout.rs`, `src/render/pipeline.rs`
- **Open Questions to Investigate**:
  1. Should explicit global element surface color reuse `globals.bg` (with separator bg scoped to `outer_bar_bg` when caps/capsule fill are active) or add a dedicated `globals.surface_bg` / `globals.element_bg` field to preserve 100% legacy non-capped `globals.bg` full-bar rendering?
  2. How should inward cutout inversion be triggered: automatically from glyph directionality vs edge (`U+E0B0`, `U+E0B8`, `U+E0BC`, etc. pointing into the body), explicitly via a `cap_join` / `cap_mode` setting, or automatic-with-override?
  3. How should adjacent equal-background segments separate in seamless chained Powerline mode (thin PUA divider `U+E0B1`/`U+E0B3`, optional alternating `surface_alt`, or category/accent fill stepping), and what should Nerd Font Off emit for both cutout and chained shapes?
  4. Which solid vs outline glyphs trigger automatic surface fill under `capsule_fill: "auto"`, and should `▌` / `▐` half-blocks auto-orient so the filled half touches the element body?
