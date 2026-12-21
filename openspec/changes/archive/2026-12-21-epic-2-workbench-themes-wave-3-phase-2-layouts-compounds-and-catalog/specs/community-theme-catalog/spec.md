# Spec Delta

## ADDED Requirements

### Requirement: Powerline layout addition and orthogonal legacy nerd-font layout classification
`builtin_presets()` SHALL expose six `ThemeKind::Layout` presets in deterministic order (`default`, `minimal`, `compact`, `detailed`, `powerline`, `nerd-font`), where `powerline` uses Powerline `\u{e0b1}` separators without hardcoded per-widget `options.icon`, and `nerd-font` is reclassified from `Compound` to `Layout` while keeping its legacy ID, `"nerd-font"` tag, Powerline separator, and explicit glyph options.

#### Scenario: Applying powerline or legacy nerd-font preserves an active Color theme palette
- **WHEN** `apply_preset` applies `kanagawa-wave` (`ThemeKind::Color`) and then applies `powerline` or `nerd-font` (`ThemeKind::Layout`) with default options
- **THEN** `lines` and layout globals update to the chosen layout while `globals.palette` remains `kanagawa-wave`'s palette, `powerline` widgets omit hardcoded `options.icon`, and `nerd-font` preserves its legacy explicit glyph options and `"nerd-font"` tag

### Requirement: Three curated Compound showcase pairings alongside high-contrast
`builtin_presets()` SHALL expose four `ThemeKind::Compound` presets (`high-contrast`, `kanagawa-powerline`, `tokyo-night-detailed`, and `catppuccin-compact`), where each showcase preset combines its named built-in layout (`powerline`, `detailed`, or `compact`) with its paired built-in color palette (`kanagawa-wave`, `tokyo-night`, or `catppuccin-mocha`) while keeping `high-contrast` unchanged.

#### Scenario: Applying each Compound showcase updates layout and palette atomically
- **WHEN** `apply_preset` applies `kanagawa-powerline`, `tokyo-night-detailed`, or `catppuccin-compact` onto a default config
- **THEN** `lines`, structural layout globals, and `globals.palette` update to the paired layout and palette in one call while `use_theme_bg`, `nerd_font`, `color_level`, `number_format`, and `_local` metadata stay unchanged
