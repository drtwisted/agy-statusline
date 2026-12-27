# Design

## Context

Wave 1 implements the schema, palette, style-cascade, cap-geometry, and layout-engine foundation for `epic-6-element-shapes`. Today:
- `ThemePalette` ([schema.rs](file:///Users/shyguy/playground/agy-statusline/src/config/schema.rs)) carries `bg` (outer bar canvas) but no elevated capsule fill (`surface` / `surface_alt`).
- `resolve_inherited_or_override_bg()` ([style.rs](file:///Users/shyguy/playground/agy-statusline/src/render/style.rs)) places `outer_bar_bg(globals)` (`palette.bg`) ahead of `globals.bg`, and `resolve_separator_style()` paints `outer_bar_bg(globals).or(globals.bg)` onto inter-element separators—causing `globals.bg` to bleed into pill gaps when `use_theme_bg: false` and vanish when `use_theme_bg: true`.
- `resolve_cap_style_for_fg()` ([caps.rs](file:///Users/shyguy/playground/agy-statusline/src/render/caps.rs)) emits only outward blending (`fg = widget.bg, bg = outer_bar_bg`), leaving single-symbol directional glyphs (`U+E0B0`, `U+E0B8`, `U+E0BC`) visually detached on the leading edge and providing no bg-to-bg chained Powerline transitions between touching segments.

## Goals / Non-Goals

**Goals:**
- Provide contrast-verified `surface` and `surface_alt` tokens across all 16 built-in Color palettes in `src/config/palettes.rs`.
- Introduce `CapsuleFillMode` (`auto | on | off`) and `CapJoinMode` (`standalone | chained`) under `schemaVersion: 1` with full `VisualGlobals` and `agyt1z:` share parity.
- Ensure adding solid caps to any layout immediately produces cohesive filled shapes without separator `bg` bleed, while keeping legacy non-capped configs (such as `high-contrast`) 100% pixel-identical.
- Support outward paired caps, automatic inward cutout cap inversion (ribbons / parallelograms), single-side filled accents, and seamless chained Powerline transitions with alternating `surface` / `surface_alt` and thin-divider fallback when adjacent backgrounds match.
- Preserve deterministic `center_mode` (`literal` / `mirror`), `MergeMode` outer capsules, `edit_mode` ghost/flex behavior, `WidgetHitSpan` monotonicity, and PUA-free Nerd Font Off parity.

**Non-Goals:**
- Curated Cap Shape recipe catalog, refactoring built-in pilled presets off `with_pill_bg()`, or CLI cap commands (Wave 2).
- TUI Settings Cap Style selector, Symbol Picker changes, or `Themes` tab chrome updates (Wave 3).

## Decisions

### Decision 1: Scope `globals.bg` to element bodies when capsule mode is active (no duplicate `surface_bg` field)
- **Choice**: Reuse `globals.bg` as the explicit global element surface override whenever capsule mode is active (`capsule_fill == On`, or `cap_join == Chained`, or `capsule_fill == Auto` with any active solid shape cap on the line/globals). In capsule mode:
  - Element body `bg` resolves as: `instance.bg` -> `inherited.bg` (if `inherit_colors`) -> `globals.bg` -> `palette.surface` (or `surface_alt` on odd chained segments) -> neutral fallback (`ColorSpec::Ansi256(237)`).
  - Inter-element separator `bg` resolves strictly as `outer_bar_bg(globals)` (`palette.bg` when `use_theme_bg`, else `None`), never inheriting `globals.bg` or `palette.surface`.
  - When capsule mode is inactive (e.g., `high-contrast`, or outline caps under `capsule_fill: auto`), `resolve_inherited_or_override_bg()` and `resolve_separator_style()` retain exact legacy precedence (`outer_bar_bg.or(globals.bg)`).
- **Rationale**: Eliminates duplicate background pickers in Settings while guaranteeing zero separator smear in capped layouts, making `globals.bg` work reliably even when `use_theme_bg: true`, and keeping legacy non-capped tests and `high-contrast` pixel-identical.
- **Alternatives considered**:
  - *Separate `globals.surface_bg` field*: rejected because two global background color slots confuse users and complicate `VisualGlobals` / Settings UX.
  - *Unconditionally dropping `globals.bg` from `resolve_separator_style()`*: rejected because `high-contrast` relies on `globals.bg = Black` painting both widgets and separators.

### Decision 2: Automatic solid-cap classification and geometric inward cutout inversion
- **Choice**: Classify cap glyphs via pure helpers in `src/render/caps.rs`:
  - `is_solid_cap_glyph(ch)` covers solid Powerline PUA glyphs (`U+E0B0`, `U+E0B2`, `U+E0B4`, `U+E0B6`, `U+E0B8`, `U+E0BA`, `U+E0BC`, `U+E0BE`, `U+E0C0`, `U+E0C2`, `U+E0C4`, `U+E0C6`, `U+E0C8`, `U+E0CA`, `U+E0CC`, `U+E0CE`, `U+E0D2`, `U+E0D4`), solid half-blocks (`▌`, `▐`), and solid corner triangles (`◢`, `◣`, `◤`, `◥`). Under `capsule_fill: auto`, a widget (or merged capsule) activates capsule surface fill if its resolved leading or trailing cap contains any solid cap glyph.
  - `is_inward_cutout_cap(symbol, side)` detects when a directional solid cap's filled face sits away from the widget body:
    - On `CapSide::Start`: right-pointing/left-filled solids (`U+E0B0`, `U+E0B4`, `U+E0B8`, `U+E0BC`, `U+E0C0`, `U+E0C4`, `U+E0C8`, `U+E0CC`, `U+E0D4`, `▌`, `◤`, `◣`) cut *inward* into the start edge.
    - On `CapSide::End`: left-pointing/right-filled solids (`U+E0B2`, `U+E0B6`, `U+E0BA`, `U+E0BE`, `U+E0C2`, `U+E0C6`, `U+E0CA`, `U+E0CE`, `U+E0D2`, `▐`, `◥`, `◢`) cut *inward* into the end edge.
  - Inward cutout styling emits `fg = outer_bar_bg(globals).or(palette.bg).or(Some(BasicColor::Black))` on `bg = widget_base_style.bg` (`bold: false, dim: false`), unless an explicit `start_cap_fg` / `end_cap_fg` override is provided (in which case explicit `fg` renders on `widget_base_style.bg` for cutouts or `outer_bar_bg` for outward caps).
  - Under `center_mode: literal | mirror`, cutout direction is evaluated on the *post-swap/post-mirror* glyph at its rendered side (`Start` for leading slot, `End` for trailing slot), so right-side mirrored ribbons stay geometrically accurate!
- **Rationale**: Users can place a single directional glyph (`U+E0B0`, `U+E0B8`, `U+E0BC`) on both ends and immediately get a crisp chevron ribbon or parallelogram with zero extra invert flags, while outline brackets `( )` / `[ ]` stay transparent under `auto`.
- **Alternatives considered**:
  - *Explicit `cap_invert` enum*: rejected because every solid Powerline glyph's geometry already encodes which edge touches the body; requiring a second flag recreates the broken-by-default UX.

### Decision 3: Explicit `cap_join` (`standalone | chained`) + `ThemePalette.surface_alt` + thin-divider fallback
- **Choice**:
  - Add `CapJoinMode` (`Standalone` default, `Chained`) to `GlobalConfig` / `VisualGlobals` (`serde(rename_all = "snake_case")`, omitted when `Standalone`).
  - Add `surface: Option<ColorSpec>` and `surface_alt: Option<ColorSpec>` to `ThemePalette` and populate both across all 16 built-in Color palettes (verifying `fg >= 4.5:1` and severity/widget accents `>= 3.0:1` against both `surface` and `surface_alt`, plus `surface != surface_alt != bg`). When no palette is active, neutral fallback alternates `Ansi256(237)` and `Ansi256(239)`.
  - In `CapJoinMode::Chained` inside `src/render/layout.rs`:
    - Contiguous non-merged content runs (broken by `FlexSpacer` or `EditGhost` or explicit `separator` widget) form a **chained run**.
    - Uncolored segments in a chained run alternate `surface` (even index) and `surface_alt` (odd index) unless `instance.bg` or `globals.bg` pins a concrete background.
    - Between adjacent segments `A` (`left_bg`) and `B` (`right_bg`) in a chained run:
      - Suppress `default_separator`, `A`'s trailing cap, and `B`'s leading cap, and emit **one boundary transition run** attributed to `A`'s `WidgetHitSpan` (keeping hit spans contiguous and monotonic):
        - Pick the boundary glyph from `A`'s resolved trailing cap (or `B`'s resolved leading cap if `A` has none; defaulting to `U+E0B0` if neither sets a directional glyph when `cap_join == Chained`).
        - If `left_bg != right_bg`: emit the solid transition glyph with `fg = left_bg, bg = right_bg` (or inverted `fg = right_bg, bg = left_bg` if the chosen glyph points left, e.g. `U+E0B2`, `U+E0B6`, `U+E0BA`, `U+E0BE`, so right-half mirrored Powerline runs under `center_mode: mirror` seamlessly point inward!).
        - If `left_bg == right_bg`: emit the matching thin Powerline divider (`U+E0B0 -> U+E0B1`, `U+E0B2 -> U+E0B3`, `U+E0B4 -> U+E0B5`, `U+E0B6 -> U+E0B7`, `U+E0B8 -> U+E0B9`, `U+E0BA -> U+E0BB`, `U+E0BC -> U+E0BD`, `U+E0BE -> U+E0BF`, fallback `"│"`) styled with `fg = palette.separator.or(palette.muted).or(left.fg)` on `bg = left_bg`.
    - Outer left edge of the first segment and outer right edge of the last segment in each chained run keep their resolved `start_cap` and `end_cap` (with outward/cutout rules against `outer_bar_bg`).
    - Under Nerd Font Off: solid PUA chained transitions degrade to empty when `left_bg != right_bg` (clean adjacent color blocks, or 1-cell padding preserved by segment padding) and `"│"` on `left_bg` when `left_bg == right_bg`, emitting zero `U+E000..=U+F8FF` codepoints.
- **Rationale**: Prevents invisible `fg == bg` arrows, gives immediate alternating Powerline polish with zero per-widget configuration, preserves zero-gap standalone pills under `standalone`, and handles `center_mode: mirror` cleanly on right-side chained runs.
- **Alternatives considered**:
  - *Auto-chaining on empty separator*: rejected because zero-gap standalone pills (`◖a◗◖b◗`) are visually distinct from chained bg-to-bg Powerline bars.
  - *Single `surface` without `surface_alt`*: rejected because uniform-surface chained bars would never show solid bg-to-bg arrows unless users hand-colored every widget.

### Decision 4: Atomic Phase Decomposition
Wave 1 decomposes into three sequential, independently verifiable Tier 3 phase handoffs preserving `<wave-prefix>` (`epic-6-element-shapes-wave-1`):

1. **`epic-6-element-shapes-wave-1-phase-1-surface-schema-and-palettes`**:
   - Add `CapsuleFillMode` (`Auto`, `On`, `Off`) and `CapJoinMode` (`Standalone`, `Chained`) to `src/config/schema.rs` (`GlobalConfig`) and `src/config/presets.rs` (`VisualGlobals`, `ThemeKind::Layout` apply rules).
   - Add `surface` and `surface_alt` to `ThemePalette` and populate contrast-verified tokens across all 16 built-in Color palettes in `src/config/palettes.rs`.
   - Extend contrast tests (`builtin_color_palettes_meet_polarity_wcag_contrast_and_distinctness`), schema serde tests, `VisualGlobals` orthogonal composition tests, and `theme_share` `.json` / `agyt1z:` round-trip tests.
2. **`epic-6-element-shapes-wave-1-phase-2-capsule-surface-and-cutout-caps`**:
   - Implement `is_solid_cap_glyph`, `is_inward_cutout_cap`, `thin_divider_for_solid_cap`, and `capsule_mode_active` helpers in `src/render/caps.rs` and `src/render/style.rs`.
   - Update element background resolution (`instance.bg -> inherited -> globals.bg -> palette.surface/surface_alt -> Ansi256(237)` when capsule mode active) and separator style isolation (`outer_bar_bg` when capsule mode active, legacy behavior when inactive).
   - Update `resolve_cap_style_for_fg` and `resolve_cap_for_slot` for automatic inward cutout inversion (`fg = outer_bar_bg.or(palette.bg).or(Black), bg = widget.bg`) and Nerd Font Off PUA-free degradation.
   - Add exhaustive unit/integration tests covering dark/light palettes, transparent vs `use_theme_bg`, legacy `high-contrast`, outward pills, outline caps, inward cutout ribbons/parallelograms, and Nerd Font Off parity.
3. **`epic-6-element-shapes-wave-1-phase-3-chained-powerline-and-center-mode`**:
   - Integrate `capsule_mode_active`, alternating `surface` / `surface_alt` indexing across chained runs, and seamless `CapJoinMode::Chained` boundary transitions (solid `fg = left.bg, bg = right.bg` or directional inverse, plus thin-divider fallback when `left.bg == right.bg`) in `src/render/layout.rs`.
   - Verify interaction with `MergeMode::Merge` / `MergeNoPadding` outer capsules, `CenterMode::Literal` and `CenterMode::Mirror` midpoint reflection (re-evaluating cutout & chained direction post-mirror), `edit_mode` ghost chips / `flex_spacer` splits, Stage 2/3 width truncation, `WidgetHitSpan` monotonicity, and Nerd Font Off parity.

## Risks / Trade-offs

- **Cutout fg on transparent terminals without a palette**: When `use_theme_bg == false` and `palette == None`, terminal ANSI cannot draw a transparent foreground glyph over `bg = widget.bg`; falling back to `BasicColor::Black` works cleanly on dark terminals, and users on light transparent terminals can enable `use_theme_bg` or set a palette (whose `palette.bg` is light!) so the cutout matches their light terminal background!
- **Chained boundary `WidgetHitSpan` ownership**: Attributing the 1-cell boundary transition between segment `A` and `B` to `A` keeps all hit spans contiguous with zero dead gap pixels while preserving monotonic `start_col < end_col` ordering.
- **Stage 3 narrow-terminal truncation**: When a chained line overflows `max_width` down to a single widget, existing Stage 3 cap stripping drops outer caps cleanly so `display_width <= max_width` always holds.
