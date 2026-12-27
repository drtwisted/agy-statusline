## MODIFIED Requirements

### Requirement: Powerline layout addition and orthogonal legacy nerd-font layout classification
`builtin_presets()` SHALL expose `powerline` as a `ThemeKind::Layout` preset using chained Powerline transitions (`cap_join: CapJoinMode::Chained`, `end_cap: "\u{e0b0}"`, `default_padding: 1`, `default_separator: None`) without hardcoded per-widget `options.icon` or `bg`, and keep `nerd-font` as a `ThemeKind::Layout` preset with its legacy ID, `"nerd-font"` tag, `\u{e0b1}` separator, and explicit glyph options.

#### Scenario: Applying powerline or legacy nerd-font preserves an active Color theme palette
- **WHEN** `apply_preset` applies `kanagawa-wave` (`ThemeKind::Color`) and then applies `powerline` or `nerd-font` (`ThemeKind::Layout`) with default options
- **THEN** `lines` and layout globals update to the chosen layout while `globals.palette` remains `kanagawa-wave`'s palette, `powerline` uses `cap_join: Chained` with `end_cap: "\u{e0b0}"` and adapts to `palette.surface`/`surface_alt` without hardcoded `widget.bg` or `options.icon`, and `nerd-font` preserves its legacy explicit glyph options and `"nerd-font"` tag

### Requirement: Built-in Pilled Layout and four curated Compound pilled showcase themes
`builtin_presets()` SHALL expose 31 built-in presets in deterministic `Layout -> Color -> Compound` order (`7 Layout`, `16 Color`, `8 Compound`), where `pilled` and the four `*-pilled` Compound presets omit hardcoded per-widget `widget.bg` overrides and rely on `palette.surface` + `capsule_fill: auto` (falling back to `Ansi256(237)`) so Color themes compose orthogonally.

#### Scenario: Listing and verifying all five built-in pilled presets in catalog order
- **WHEN** `builtin_presets()` is called and `pilled` is composed with any `ThemeKind::Color` preset
- **THEN** all 31 built-in presets appear in deterministic order, none of the 5 pilled presets stamp hardcoded per-widget `bg` overrides, `pilled` dynamically fills with the active Color theme's `palette.surface` (or `Ansi256(237)` when unstyled), `catppuccin-pilled`/`tokyo-night-pilled`/`kanagawa-pilled` render with their palette's `surface`, and `center-pilled` mirrors directional caps across its `flex_spacer`

### Requirement: Pilled theme contrast, multi-color-level downsampling, and Nerd Font Off parity
Every built-in pilled and chained Powerline theme SHALL maintain readable contrast against its `surface`/`surface_alt` fills (`>= 4.5:1` primary fg, `>= 3.0:1` semantic widget accents), keep foregrounds distinct from backgrounds across `Truecolor`, `Ansi256`, `Basic16`, and `None`, emit zero BMP PUA (`U+E000..=U+F8FF`) codepoints under `NerdFontMode::Off`, exit 0 in `agy-statusline preview --preset <id>`, and lock deterministic golden snapshots.

#### Scenario: Rendering all built-in pilled themes across color levels and Nerd Font modes
- **WHEN** `pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, `center-pilled`, `powerline`, and `kanagawa-powerline` render across `Truecolor`, `Ansi256`, `Basic16`, and `None` under both `NerdFontMode::On` and `NerdFontMode::Off` (and both `use_theme_bg: false` and `true`)
- **THEN** all display-width, plain-text, and `WidgetHitSpan` invariants pass, `NerdFontMode::On` emits pill-blended or chained Powerline caps (with right-side mirrored caps on `center-pilled`), `NerdFontMode::Off` emits zero `U+E000..=U+F8FF` codepoints, `ColorLevel::None` emits zero ANSI escapes, and `preview --preset <id>` exits 0 for all 31 built-in preset IDs
