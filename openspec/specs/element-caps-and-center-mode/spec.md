# element-caps-and-center-mode Specification

## Purpose

Defines pure element cap symbol resolution, auto pill-blend cap color inheritance with explicit overrides, directional glyph reflection for center-mode mirroring, and deterministic Nerd Font Off BMP PUA degradation for caps and separators.

## Requirements

### Requirement: Effective cap symbol resolution and ANSI control sanitization
Element cap symbol resolution SHALL resolve per-widget `start_cap` / `end_cap` before `GlobalConfig` `start_cap` / `end_cap`, treat explicit empty string (`Some("")`) as suppression of the global cap, strip ANSI escape sequences and ASCII control characters, and return `None` when the sanitized result is empty.

#### Scenario: Resolving inherited, suppressed, and overridden cap symbols
- **WHEN** `GlobalConfig` sets `start_cap: Some("\u{e0b6}")` and widgets specify `start_cap: None`, `start_cap: Some("")`, and `start_cap: Some("▌")`
- **THEN** resolution returns `Some("\u{e0b6}")`, `None`, and `Some("▌")` respectively, stripping any embedded ANSI escapes or ASCII control characters

### Requirement: Auto pill-blend cap coloring with explicit overrides
Rendered `start_cap` and `end_cap` symbols SHALL resolve `outer_bar_bg` as `palette.bg` when `use_theme_bg` is enabled (else `None`), apply explicit `instance` or `globals` cap foreground overrides first, otherwise auto pill-blend (`cap.fg = widget.bg`, `cap.bg = outer_bar_bg`, non-bold, non-dim) whenever `widget.bg` is present and distinct from `outer_bar_bg`, and otherwise fall back to `widget.fg` on `outer_bar_bg`.

#### Scenario: Pill-blending solid widget on transparent and themed bar surfaces
- **WHEN** a widget with `bg: "#313244"` resolves cap style under `use_theme_bg: false` versus `use_theme_bg: true` (`palette.bg: "#1e1e2e"`) with no explicit cap fg override
- **THEN** cap style resolves to `fg: Some(#313244), bg: None` when transparent and `fg: Some(#313244), bg: Some(#1e1e2e)` when `use_theme_bg` is enabled

#### Scenario: Falling back cleanly on transparent widgets or same-bg widgets and honoring explicit overrides
- **WHEN** a widget has `bg: None`, shares `widget.bg == outer_bar_bg`, or specifies `start_cap_fg` / `end_cap_fg`
- **THEN** an explicit cap fg override wins whenever present, and otherwise the cap falls back to `widget.fg` so caps never render invisible

### Requirement: Directional glyph reflection for center-mode mirror
Directional glyph reflection SHALL map paired Powerline/pill glyphs, half-blocks, and paired brackets/chevrons/slashes 1-to-1 to their horizontal mirror counterparts with identical display width and reverse grapheme order for multi-grapheme cap strings, while leaving symmetric symbols unchanged.

#### Scenario: Mirroring directional Powerline, bracket, and multi-grapheme caps preserves width
- **WHEN** directional reflection runs on `"\u{e0b6}"`, `"\u{e0b0}"`, `"\u{e0b8}"`, `"▌"`, `"("`, `"[>"`, and `"│"`
- **THEN** outputs are `"\u{e0b4}"`, `"\u{e0b2}"`, `"\u{e0ba}"`, `"▐"`, `")"`, `"<]"`, and `"│"`, each preserving exact display width and round-tripping back to the original under double reflection

### Requirement: Deterministic Nerd Font Off PUA cap and separator degradation
When Nerd Font is disabled (`nerd_font == false`), PUA degradation SHALL convert solid BMP PUA Powerline/pill caps on widgets with a distinct resolved `bg` into a 1-cell space styled with `widget.bg`, strip solid PUA caps to empty on transparent/same-bg widgets, map thin PUA separators to deterministic UTF-8/ASCII glyphs (`│`, `·`, `/`, `\`), and strip all remaining BMP PUA (`U+E000..=U+F8FF`) codepoints.

#### Scenario: Degrading solid PUA caps, thin PUA separators, and unknown PUA glyphs cleanly
- **WHEN** Nerd Font Off degradation evaluates `"\u{e0b6}"` (with and without distinct widget `bg`), `" \u{e0b1} "`, `"\u{e0b5}"`, `"\u{e0b9}"`, `"\u{e0bd}"`, and `"\u{f135}"`
- **THEN** zero `U+E000..=U+F8FF` codepoints remain, `"\u{e0b6}"` produces a 1-cell `widget.bg` space when `has_distinct_widget_bg` is true and empty when false, and thin PUA separators map deterministically to `"│"`, `"·"`, `"/"`, and `"\\"`
