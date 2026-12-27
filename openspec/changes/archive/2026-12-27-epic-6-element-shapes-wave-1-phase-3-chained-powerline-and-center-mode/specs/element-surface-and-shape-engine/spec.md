## Purpose

Defines the end-to-end element surface and shape layout engine, including capsule-mode background fills with separator gap isolation, solid-cap classification and automatic inward cutout inversion, and seamless chained Powerline transitions with alternating surfaces, thin-divider fallbacks, `MergeMode` / `CenterMode` composition, and PUA-free Nerd Font Off parity.

## ADDED Requirements

### Requirement: Capsule-mode layout surface activation and separator isolation
The layout engine SHALL activate capsule-mode surface fill per capsule when `cap_join == chained`, `capsule_fill == on`, or `capsule_fill == auto` with any active solid cap on the capsule, pass line-level capsule mode into separator resolution so inter-element separators stay strictly on `outer_bar_bg`, and leave non-capped legacy layouts (`high-contrast`) and outline caps under `capsule_fill: auto` unchanged.

#### Scenario: Rendering standalone solid pills, outline caps, and legacy high-contrast layouts
- **WHEN** the layout engine renders lines with solid pills (`U+E0B6`/`U+E0B4`) under `use_theme_bg: false` and `use_theme_bg: true`, outline brackets `(`/`)` under `capsule_fill: auto` versus `on`, and non-capped `high-contrast` (`globals.bg: Black`)
- **THEN** solid pills automatically fill widget bodies (`globals.bg` before `palette.surface` / `Ansi256(237)`) while separators remain on `outer_bar_bg`, outline brackets stay transparent under `auto` and fill under `on`, and `high-contrast` paints both widgets and separators identically to legacy output

### Requirement: Automatic inward cutout caps and post-mirror center-mode orientation
The layout engine SHALL resolve leading and trailing outer caps via side-aware cutout styling (`CapSide::Start` and `CapSide::End`) and re-evaluate inward cutout orientation after `center_mode` (`literal` or `mirror`) swaps or reflects right-half caps so single-symbol directional ribbons and parallelograms render cleanly on both halves of the bar.

#### Scenario: Single-symbol directional ribbons and parallelograms under center_mode literal and mirror
- **WHEN** a line sets `start_cap` and `end_cap` to `"\u{e0b0}"` (or `"\u{e0b8}"`) across left and right widgets separated by a `flex_spacer` under `center_mode: "off"`, `"literal"`, and `"mirror"`
- **THEN** left-side capsules invert their leading edge (`fg = outer_bar_bg/palette.bg/Black, bg = widget.bg`) and pill-blend their trailing edge, right-side capsules re-evaluate inward/outward orientation on their post-swap/post-mirror glyphs, and column widths remain monotonic

### Requirement: Seamless chained Powerline runs with alternating surfaces and thin dividers
When `cap_join` is `chained`, the layout engine SHALL group contiguous non-merged content capsules into chained runs alternating `surface` and `surface_alt`, replace inner separators and touching caps with a single transition run owned by the left `WidgetHitSpan` (solid when backgrounds differ, thin divider on `left.bg` when equal), preserve outer caps, `MergeMode`, `center_mode`, `edit_mode`, and truncation bounds, and emit zero BMP PUA under Nerd Font Off.

#### Scenario: Chaining alternating surfaces, equal-bg thin dividers, MergeMode, center_mode mirror, and Nerd Font Off
- **WHEN** the layout engine renders a `cap_join: chained` line containing alternating default-surface widgets, two equal-background widgets, a `MergeMode::Merge` pair, a `flex_spacer` separating a right-side chained run under `center_mode: mirror`, and an `edit_mode` ghost chip under both Nerd Font On and Nerd Font Off
- **THEN** uncolored adjacent capsules alternate `surface` and `surface_alt` with solid transitions owned by the left widget's `WidgetHitSpan`, equal-bg neighbors emit thin dividers on `left.bg`, merged pairs share one surface and outer edges, right-side mirrored boundaries point left with `fg = right.bg, bg = left.bg`, `EditGhost` and `FlexSpacer` break chained runs cleanly, and Nerd Font Off emits zero BMP PUA codepoints with monotonic hit spans
