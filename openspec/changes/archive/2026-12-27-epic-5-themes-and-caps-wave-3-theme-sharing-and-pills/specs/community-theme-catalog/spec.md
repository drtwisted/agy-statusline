## ADDED Requirements

### Requirement: Built-in Pilled Layout and four curated Compound pilled showcase themes
`builtin_presets()` SHALL expand from 26 to 31 built-in presets in deterministic `Layout -> Color -> Compound` order by adding one `ThemeKind::Layout` preset (`pilled`) and four `ThemeKind::Compound` presets (`catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, and `center-pilled`), all constructed strictly from Wave 1's cap, separator, and `center_mode` primitives without hardcoded per-widget `options.icon`.

#### Scenario: Listing and verifying all five built-in pilled presets in catalog order
- **WHEN** `builtin_presets()` is called
- **THEN** it returns 31 built-in presets (7 `Layout`, 16 `Color`, 8 `Compound`) where `pilled` appears as the 7th `Layout` preset with rounded `start_cap` (`\u{e0b6}`) / `end_cap` (`\u{e0b4}`), and `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, and `center-pilled` appear as `Compound` presets using elevated surface pill backgrounds paired with semantic palette accent foregrounds, with `center-pilled` configuring `center_mode: CenterMode::Mirror` and directional caps across a `flex_spacer`

### Requirement: Pilled theme contrast, multi-color-level downsampling, and Nerd Font Off parity
Every new built-in pilled theme SHALL maintain readable foreground contrast against its elevated pill surface background (`>= 4.5:1` primary fg, `>= 3.0:1` semantic widget accents), keep foregrounds distinct from pill backgrounds across `Truecolor`, `Ansi256`, `Basic16`, and `None`, emit zero BMP PUA (`U+E000..=U+F8FF`) codepoints under `NerdFontMode::Off`, exit 0 in `agy-statusline preview --preset <id>`, and lock deterministic golden snapshots.

#### Scenario: Rendering all built-in pilled themes across color levels and Nerd Font modes
- **WHEN** `pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, and `center-pilled` render across `Truecolor`, `Ansi256`, `Basic16`, and `None` under both `NerdFontMode::On` and `NerdFontMode::Off` (and both `use_theme_bg: false` and `true`)
- **THEN** all display-width, plain-text, and `WidgetHitSpan` invariants pass, `NerdFontMode::On` emits pill-blended caps (with right-side mirrored caps on `center-pilled`), `NerdFontMode::Off` emits zero `U+E000..=U+F8FF` codepoints, `ColorLevel::None` emits zero ANSI escapes, and `preview --preset <id>` exits 0 for all 31 built-in preset IDs
