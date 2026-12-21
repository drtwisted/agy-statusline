# render-width-color-and-style Specification

## Purpose

Defines the Phase 1 foundation of `src/render/`: escape-free Unicode grapheme display-width measurement, ANSI stripping and grapheme-safe truncation, `ColorLevel` detection and downsampling with SGR/OSC 8 serialization, and widget/global style cascade and adjacent-merge boundary rules.

## Requirements

### Requirement: Extended grapheme display width and ANSI-stripping utilities
The width module SHALL strip ANSI escape sequences (CSI, BEL/ST-terminated OSC, DCS/SOS/PM/APC, and 2-byte/nF ESC sequences) and measure terminal display width per extended grapheme cluster—counting compound ZWJ/VS16/flag/keycap emoji clusters as 2 cells, Private Use Area Nerd Font glyphs as 1 cell, and control bytes or combining marks as 0 cells.

#### Scenario: Measuring ASCII, CJK, compound emoji, Nerd Font icons, and ANSI-wrapped strings
- **WHEN** `display_width` and `display_width_plain` measure ASCII text, wide CJK characters, ZWJ/VS16 emoji sequences, Private Use Area Nerd Font icons (`\u{e0a0}`, `\u{e0b1}`), combining marks, and strings wrapped in ANSI SGR or ST/BEL-terminated OSC 8 escapes
- **THEN** ANSI and OSC 8 escapes contribute `0` width, CJK and compound emoji graphemes measure `2` cells, Nerd Font PUA glyphs measure `1` cell, and combining marks or control characters measure `0` cells

### Requirement: Grapheme-safe ellipsis truncation within an exact cell budget
The width module SHALL truncate escape-free text to a target column budget without splitting UTF-8 codepoints or extended grapheme clusters, appending ASCII `...` whenever truncation occurs and the budget is at least 4 cells, or hard-clipping within the exact budget when below 4 cells.

#### Scenario: Truncating strings across wide, normal, and ultra-narrow budgets
- **WHEN** `truncate_to_width` truncates strings containing ASCII, wide CJK, and emoji graphemes at budgets of `>= 4`, `1..=3`, `0`, and widths greater than or equal to the string width
- **THEN** strings already within budget return unchanged with `truncated == false`, overflowing strings at budget `>= 4` end with `...` and have `display_width <= max_width`, overflowing strings at budget `1..=3` hard-clip without `...`, budget `0` returns empty text, and no grapheme cluster is split

### Requirement: Deterministic ColorLevel detection, color downsampling, and SGR/OSC 8 emission
The color module SHALL resolve `ColorLevel` (`Auto`, `None`, `Basic16`, `Ansi256`, `Truecolor`) from explicit overrides or `NO_COLOR`/`COLORTERM`/`TERM` environment signals, downsample RGB and 256-color values to the active color ceiling, emit well-formed ANSI SGR sequences with resets, and wrap sanitized URLs in ST-terminated OSC 8 hyperlinks (`\x1b]8;;<url>\x1b\\...`).

#### Scenario: Resolving ColorLevel::Auto from environment signals
- **WHEN** `resolve_color_level` evaluates `ColorLevel::Auto` with `NO_COLOR=1`, `COLORTERM=truecolor`, `TERM=xterm-256color`, `TERM=dumb`, or empty environment values
- **THEN** `NO_COLOR=1` and `TERM=dumb` resolve to `None`, `COLORTERM=truecolor` resolves to `Truecolor`, `TERM=xterm-256color` resolves to `Ansi256`, and empty environment values fall back to `Basic16`

#### Scenario: Downsampling colors and emitting SGR plus ST-terminated OSC 8 hyperlinks
- **WHEN** `format_styled_text` renders a truecolor `#ff5500` foreground and `Ansi256(240)` background with bold/dim attributes and an `https://` hyperlink across `Truecolor`, `Ansi256`, `Basic16`, and `None` levels
- **THEN** `Truecolor` emits `38;2;255;85;0`, `Ansi256` maps RGB to the nearest xterm-256 index, `Basic16` maps colors to standard 16-color SGR codes, `None` omits all SGR escape sequences, and the hyperlink wraps visible text in `\x1b]8;;https://...\x1b\\` and `\x1b]8;;\x1b\\` with zero effect on `display_width`

### Requirement: Widget/global style cascade, dim_parens, inherit_colors, and merge padding rules
The style module SHALL resolve per-span `ResolvedStyle` (`fg`, `bg`, `bold`, `dim`) according to deterministic precedence (`WidgetInstance` override -> `globals.inherit_colors` predecessor color -> `OutputSpan` hint & `SpanRole` rules -> `GlobalConfig` default), honor `dim_parens` on `SpanRole::Paren` spans and explicit `dim: Some(false)` suppression, and resolve adjacent `MergeMode` separator suppression and `MergeNoPadding` boundary padding stripping.

#### Scenario: Resolving span style precedence across overrides, hints, dim_parens, and inherit_colors
- **WHEN** `resolve_span_style` evaluates spans with `SpanRole::Paren`, `SpanRole::Muted`, `fg_hint`, `globals.inherit_colors = true`, `globals.global_bold = true`, and explicit `WidgetInstance` overrides (`fg`, `dim: Some(false)`, `dim_parens: Some(true)`)
- **THEN** explicit widget overrides win over inherited colors, span hints, and global defaults; `dim_parens: Some(true)` dims `Paren` spans without dimming `Value` spans; `dim: Some(false)` suppresses dim even on `Muted`/`Paren` spans; and `inherit_colors` fills unset widget colors from the preceding visible widget

#### Scenario: Computing boundary padding and separator suppression for MergeMode variants
- **WHEN** `resolve_slot_padding` and `suppresses_separator` evaluate `MergeMode::Off`, `MergeMode::Merge`, and `MergeMode::MergeNoPadding` with a `PaddingSpec`
- **THEN** `Off` keeps separators and full padding, `Merge` suppresses the inter-widget separator while keeping inner padding, and `MergeNoPadding` suppresses both the inter-widget separator and the inner padding on the touching boundary

### Requirement: ThemePalette semantic style cascade for span roles, severities, and separators
The style module SHALL resolve `ThemePalette` below `WidgetInstance` overrides, `inherit_colors`, and `OutputSpan.fg_hint` and above `globals.fg`/`globals.bg`, mapping `Muted`/`Paren`/`Label` spans to `palette.muted`, `Icon`/`Value`/`Normal` spans to elevated `Severity` then widget/category accents and `palette.fg`, gating `palette.bg` on `globals.use_theme_bg`, and styling default separators via `palette.separator`.

#### Scenario: Resolving role, severity, widget/category accent, and transparent-vs-themed background precedence
- **WHEN** context-aware style resolution evaluates spans across `Icon`, `Label`, `Value`, `Paren`, and `Muted` roles for normal and elevated (`Info`, `Success`, `Warning`, `Critical`) severities under an active `ThemePalette` with `use_theme_bg` toggled `false` vs. `true`
- **THEN** explicit `instance.fg`/`bg`, `inherit_colors`, and `span.fg_hint` take highest precedence, `Paren`/`Muted` resolve `palette.muted`, `Label` resolves `palette.muted` before widget/category accents, `Icon`/`Value`/`Normal` resolve elevated severity before widget override then category accent then `palette.fg`, `palette.bg` applies only when `use_theme_bg == true`, and `resolve_separator_style` resolves `palette.separator -> palette.muted -> palette.fg -> globals.fg`

#### Scenario: Preserving compatibility with existing callers when no ThemePalette is configured
- **WHEN** `globals.palette` is `None` or legacy `resolve_span_style` is invoked directly without palette context
- **THEN** resolved foreground, background, bold, and dim attributes match existing Wave 6 behavior identically

### Requirement: Deterministic Nerd Font resolution in RenderOptions
`RenderOptions` SHALL carry injectable `nerd_font_override` and `nerd_font_detected` flags so `resolve_nerd_font(&globals)` evaluates `nerd_font_override` -> `globals.nerd_font` (`On` => `true`, `Off` => `false`, `Auto` => `nerd_font_detected.unwrap_or(false)`), keeping `RenderOptions::default()` pure and deterministic (`false`) while `RenderOptions::from_env()` and `CliEnv::to_render_options()` supply cached host detection.

#### Scenario: Evaluating RenderOptions Nerd Font precedence without host environment leakage
- **WHEN** `RenderOptions::default()` and `RenderOptions` configured with `nerd_font_detected = Some(true)` or `nerd_font_override = Some(false)` resolve `NerdFontMode::Auto`, `On`, and `Off`
- **THEN** `RenderOptions::default()` resolves `Auto` to `false` with zero filesystem access, `nerd_font_detected = Some(true)` resolves `Auto` to `true` and `Off` to `false`, and `nerd_font_override` overrides all config modes
