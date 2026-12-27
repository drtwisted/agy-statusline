## MODIFIED Requirements

### Requirement: Auto pill-blend cap coloring with explicit overrides
Rendered `start_cap` and `end_cap` symbols SHALL resolve `outer_bar_bg` as `palette.bg` when `use_theme_bg` is enabled (else `None`), apply explicit `instance` or `globals` cap foreground overrides first, otherwise invert inward cutout solid caps (`fg = outer_bar_bg.or(palette.bg).or(Black), bg = widget.bg`) or pill-blend outward caps (`fg = widget.bg, bg = outer_bar_bg`) whenever `widget.bg` is distinct from `outer_bar_bg`, falling back to `widget.fg` on `outer_bar_bg`.

#### Scenario: Pill-blending solid widget on transparent and themed bar surfaces
- **WHEN** a widget with `bg: "#313244"` resolves outward cap style under `use_theme_bg: false` versus `use_theme_bg: true` (`palette.bg: "#1e1e2e"`) with no explicit cap fg override
- **THEN** cap style resolves to `fg: Some(#313244), bg: None` when transparent and `fg: Some(#313244), bg: Some(#1e1e2e)` when `use_theme_bg` is enabled

#### Scenario: Inverting inward cutout caps on transparent and themed bar surfaces
- **WHEN** a widget with `bg: "#313244"` resolves an inward cutout cap (`U+E0B0` on `Start`, or `U+E0B2` on `End`) under `use_theme_bg: false` and `use_theme_bg: true` (`palette.bg: "#1e1e2e"`)
- **THEN** the inward cutout cap resolves `fg: Some(#1e1e2e), bg: Some(#313244)` (falling back to `BasicColor::Black` fg only when no `palette.bg` exists), and an explicit cap fg override renders on `bg: Some(#313244)`

#### Scenario: Falling back cleanly on transparent widgets or same-bg widgets and honoring explicit overrides
- **WHEN** a widget has `bg: None`, shares `widget.bg == outer_bar_bg`, or specifies `start_cap_fg` / `end_cap_fg`
- **THEN** an explicit cap fg override wins whenever present, and otherwise the cap falls back to `widget.fg` so caps never render invisible

### Requirement: Deterministic Nerd Font Off PUA cap and separator degradation
When Nerd Font is disabled (`nerd_font == false`), PUA degradation SHALL convert outward and inward solid BMP PUA Powerline/pill caps on widgets with a distinct resolved `bg` into 1-cell `widget.bg` spaces, strip solid PUA caps on transparent/same-bg widgets, map thin PUA separators to deterministic UTF-8/ASCII glyphs (`│`, `·`, `/`, `\`), and strip all remaining BMP PUA (`U+E000..=U+F8FF`) codepoints.

#### Scenario: Degrading solid PUA caps, thin PUA separators, and unknown PUA glyphs cleanly
- **WHEN** Nerd Font Off degradation evaluates outward `"\u{e0b6}"` (with and without distinct widget `bg`), inward cutout `"\u{e0b0}"` on `Start`, `" \u{e0b1} "`, `"\u{e0b5}"`, `"\u{e0b9}"`, `"\u{e0bd}"`, and `"\u{f135}"`
- **THEN** zero `U+E000..=U+F8FF` codepoints remain, outward and inward solid caps produce a 1-cell `widget.bg` space when `has_distinct_widget_bg` is true and empty when false, and thin PUA separators map deterministically to `"│"`, `"·"`, `"/"`, and `"\\"`

## ADDED Requirements

### Requirement: Solid-cap classification and capsule-mode surface resolution with separator isolation
The style engine SHALL classify solid cap glyphs separately from outline/ASCII symbols, activate capsule fill when `cap_join == chained`, `capsule_fill == on`, or `capsule_fill == auto` with a solid cap, resolve active element `bg` via `instance.bg -> inherited.bg -> globals.bg -> palette.surface/surface_alt -> Ansi256(237)/Ansi256(239)` with separators isolated on `outer_bar_bg`, and preserve legacy non-capped `globals.bg` behavior when inactive.

#### Scenario: Capsule-mode element fill and separator gap isolation versus legacy high-contrast preservation
- **WHEN** element and separator styles resolve under capsule mode active (`use_theme_bg: false` and `use_theme_bg: true`, with `globals.bg` unset versus explicitly set, and with `alt_surface` false versus true) versus capsule mode inactive (non-capped `high-contrast` with `globals.bg: Black` or outline caps under `capsule_fill: auto`)
- **THEN** active capsule mode fills widget bodies with `globals.bg` before `palette.surface` / `palette.surface_alt` / neutral fallback (`Ansi256(237)` / `Ansi256(239)`) while keeping separator `bg` strictly at `outer_bar_bg`, and inactive capsule mode retains legacy `outer_bar_bg.or(globals.bg)` on both widgets and separators
