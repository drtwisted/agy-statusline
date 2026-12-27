# element-surface-and-shape-engine Specification

## Purpose

Defines the end-to-end element surface and shape layout engine, including elevated `ThemePalette.surface` / `surface_alt` tokens across all 16 built-in Color palettes, `CapsuleFillMode` / `CapJoinMode` schema, capsule-mode background fills with separator gap isolation, solid-cap classification and automatic inward cutout inversion, and seamless chained Powerline transitions with alternating surfaces, thin-divider fallbacks, `MergeMode` / `CenterMode` composition, and PUA-free Nerd Font Off parity.

## Requirements

### Requirement: Elevated palette surface and alternate surface tokens
`ThemePalette` SHALL support optional `surface` and `surface_alt` background color tokens under `schemaVersion: 1`, and all 16 built-in `ThemeKind::Color` palettes SHALL define elevated `surface` and distinct `surface_alt` tokens that maintain at least `4.5:1` contrast for `palette.fg` and at least `3.0:1` contrast for severity and widget accents on both dark and light polarities.

#### Scenario: Verifying surface and surface_alt contrast across built-in Color palettes
- **WHEN** all 16 built-in `ThemeKind::Color` palettes are inspected for `surface` and `surface_alt`
- **THEN** every palette provides distinct `bg`, `surface`, and `surface_alt` colors, `palette.fg` meets >= `4.5:1` contrast against both `surface` and `surface_alt`, and severity/widget accents meet >= `3.0:1` contrast against both surfaces

### Requirement: Capsule fill mode and cap join mode schema
`GlobalConfig` and `VisualGlobals` SHALL support `capsule_fill` (`auto` default, `on`, `off`) and `cap_join` (`standalone` default, `chained`) under `schemaVersion: 1`, omitting default values on serialization and deserializing legacy configs cleanly to `capsule_fill: auto` and `cap_join: standalone`.

#### Scenario: Round-tripping capsule_fill and cap_join with legacy compatibility
- **WHEN** configs specifying non-default `capsule_fill` (`on`, `off`) and `cap_join` (`chained`) alongside legacy configs omitting both keys are serialized and deserialized
- **THEN** non-default values round-trip verbatim under `schemaVersion: 1`, default values omit cleanly on serialization, and legacy configs default to `capsule_fill: auto` and `cap_join: standalone`

### Requirement: Capsule-mode element surface cascade and separator gap isolation
When capsule mode is active (`capsule_fill == on`, `cap_join == chained`, or `capsule_fill == auto` with any active solid shape cap), element backgrounds SHALL resolve via `instance.bg -> inherited.bg -> globals.bg -> palette.surface/surface_alt -> Ansi256(237)` while separators stay strictly on `outer_bar_bg`. When capsule mode is inactive, legacy `globals.bg` full-bar rendering SHALL remain unchanged.

#### Scenario: Element surface fills widgets without bleeding into separators under transparent and themed bars
- **WHEN** a layout with solid caps renders under `use_theme_bg: false` and `use_theme_bg: true` with `globals.bg` unset versus explicitly set
- **THEN** widget bodies fill with `globals.bg` (overriding `palette.surface` even when `use_theme_bg` is true) or fall back to `palette.surface` / `Ansi256(237)`, while inter-element separators stay on `outer_bar_bg`, and non-capped `high-contrast` (`globals.bg: Black`) still paints widgets and separators identically to legacy output

### Requirement: Capsule-mode layout surface activation and separator isolation
The layout engine SHALL activate capsule-mode surface fill per capsule when `cap_join == chained`, `capsule_fill == on`, or `capsule_fill == auto` with any active solid cap on the capsule, pass line-level capsule mode into separator resolution so inter-element separators stay strictly on `outer_bar_bg`, and leave non-capped legacy layouts (`high-contrast`) and outline caps under `capsule_fill: auto` unchanged.

#### Scenario: Rendering standalone solid pills, outline caps, and legacy high-contrast layouts
- **WHEN** the layout engine renders lines with solid pills (`U+E0B6`/`U+E0B4`) under `use_theme_bg: false` and `use_theme_bg: true`, outline brackets `(`/`)` under `capsule_fill: auto` versus `on`, and non-capped `high-contrast` (`globals.bg: Black`)
- **THEN** solid pills automatically fill widget bodies (`globals.bg` before `palette.surface` / `Ansi256(237)`) while separators remain on `outer_bar_bg`, outline brackets stay transparent under `auto` and fill under `on`, and `high-contrast` paints both widgets and separators identically to legacy output

### Requirement: Solid-cap classification and automatic inward cutout inversion
The cap engine SHALL classify solid shape glyphs (Powerline solid PUA `U+E0B0..U+E0D4`, solid half-blocks `▌`/`▐`, solid triangles `◢`/`◣`/`◤`/`◥`) separately from outline/ASCII symbols so `capsule_fill: auto` triggers only on solid caps, and SHALL automatically invert inward-pointing solid caps (`fg = outer_bar_bg.or(palette.bg).or(Black), bg = widget.bg`) so a single directional glyph forms complete cutout ribbons and parallelograms.

#### Scenario: Rendering outward pills, outline brackets, and inward cutout ribbons automatically
- **WHEN** a layout uses `U+E0B6`/`U+E0B4` (outward pill), `(` / `)` (outline), and `U+E0B0`/`U+E0B0` or `U+E0B8`/`U+E0B8` (single directional glyph) under `capsule_fill: auto`
- **THEN** outward pills fill bodies and paint caps `fg = widget.bg, bg = outer_bar_bg`, outline parens leave bodies transparent unless `capsule_fill: on`, and single directional `start_cap` glyphs pointing into the body invert (`fg = outer_bar_bg/palette.bg/Black, bg = widget.bg`) to form clean ribbons and parallelograms

### Requirement: Automatic inward cutout caps and post-mirror center-mode orientation
The layout engine SHALL resolve leading and trailing outer caps via side-aware cutout styling (`CapSide::Start` and `CapSide::End`) and re-evaluate inward cutout orientation after `center_mode` (`literal` or `mirror`) swaps or reflects right-half caps so single-symbol directional ribbons and parallelograms render cleanly on both halves of the bar.

#### Scenario: Single-symbol directional ribbons and parallelograms under center_mode literal and mirror
- **WHEN** a line sets `start_cap` and `end_cap` to `"\u{e0b0}"` (or `"\u{e0b8}"`) across left and right widgets separated by a `flex_spacer` under `center_mode: "off"`, `"literal"`, and `"mirror"`
- **THEN** left-side capsules invert their leading edge (`fg = outer_bar_bg/palette.bg/Black, bg = widget.bg`) and pill-blend their trailing edge, right-side capsules re-evaluate inward/outward orientation on their post-swap/post-mirror glyphs, and column widths remain monotonic

### Requirement: Seamless chained Powerline transitions with alternating fills and thin dividers
When `cap_join` is `chained`, adjacent non-merged content segments SHALL join with zero gap, alternating `palette.surface` and `palette.surface_alt` across uncolored segments and emitting one solid transition (`fg = left.bg, bg = right.bg`) when backgrounds differ or the matching thin divider on `left.bg` when equal, while preserving outer run caps, `MergeMode`, `center_mode`, `WidgetHitSpan` bounds, and PUA-free Nerd Font Off fallbacks.

#### Scenario: Chaining alternating surface segments and equal-background segments under Nerd Font On and Off
- **WHEN** three widgets render under `cap_join: chained` with `end_cap: U+E0B0` across default palette surfaces versus two widgets forced to identical `instance.bg`, under both Nerd Font On and Nerd Font Off
- **THEN** uncolored adjacent segments alternate `palette.surface` and `palette.surface_alt` with a single `fg = left.bg, bg = right.bg` solid arrow between them, equal-bg neighbors emit the thin divider `U+E0B1` on `left.bg`, outer edges keep their leading/trailing caps, and Nerd Font Off emits zero `U+E000..=U+F8FF` codepoints with monotonic hit spans

### Requirement: Seamless chained Powerline runs with alternating surfaces and thin dividers
When `cap_join` is `chained`, the layout engine SHALL group contiguous non-merged content capsules into chained runs alternating `surface` and `surface_alt`, replace inner separators and touching caps with a single transition run owned by the left `WidgetHitSpan` (solid when backgrounds differ, thin divider on `left.bg` when equal), preserve outer caps, `MergeMode`, `center_mode`, `edit_mode`, and truncation bounds, and emit zero BMP PUA under Nerd Font Off.

#### Scenario: Chaining alternating surfaces, equal-bg thin dividers, MergeMode, center_mode mirror, and Nerd Font Off
- **WHEN** the layout engine renders a `cap_join: chained` line containing alternating default-surface widgets, two equal-background widgets, a `MergeMode::Merge` pair, a `flex_spacer` separating a right-side chained run under `center_mode: mirror`, and an `edit_mode` ghost chip under both Nerd Font On and Nerd Font Off
- **THEN** uncolored adjacent capsules alternate `surface` and `surface_alt` with solid transitions owned by the left widget's `WidgetHitSpan`, equal-bg neighbors emit thin dividers on `left.bg`, merged pairs share one surface and outer edges, right-side mirrored boundaries point left with `fg = right.bg, bg = left.bg`, `EditGhost` and `FlexSpacer` break chained runs cleanly, and Nerd Font Off emits zero BMP PUA codepoints with monotonic hit spans

### Requirement: Wave 1 three-phase atomic decomposition
Wave 1 (`epic-6-element-shapes-wave-1-surface-and-shape-engine`) SHALL decompose into three sequential, independently verifiable Tier 3 phase handoffs preserving the full wave prefix: `epic-6-element-shapes-wave-1-phase-1-surface-schema-and-palettes`, `epic-6-element-shapes-wave-1-phase-2-capsule-surface-and-cutout-caps`, and `epic-6-element-shapes-wave-1-phase-3-chained-powerline-and-center-mode`.

#### Scenario: Verifying Wave 1 phase handoff scaffolding
- **WHEN** Wave 1 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase handoffs exist under `openspec/changes/` and appear in `openspec list` with concrete file and test scopes tied back to Wave 1
