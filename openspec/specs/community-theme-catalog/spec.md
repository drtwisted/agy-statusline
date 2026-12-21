# community-theme-catalog Specification

## Purpose

Defines the 16 canonical built-in Linux and developer `ThemeKind::Color` palettes in `src/config/palettes.rs`, their complete base/severity/category/widget token coverage, polarity metadata, reusable palette builders, and truecolor contrast and adjacent-widget distinctness invariants.

## Requirements

### Requirement: Sixteen built-in Color palette definitions and token completeness
The `config::palettes` module SHALL expose `builtin_color_presets()` returning 16 deterministic `ThemeKind::Color` presets led by Kanagawa (`kanagawa-wave`, `kanagawa-dragon`, `kanagawa-lotus`) and 13 curated Linux/dev palettes, each with empty `lines`, `title: None`, a `"dark"` or `"light"` polarity tag, and a `ThemePalette` populating all 8 base/severity tokens, all 8 canonical `WidgetCategory::id()` keys, and 12 targeted per-widget overrides.

#### Scenario: Listing built-in Color presets in deterministic order with complete tokens
- **WHEN** `builtin_color_presets()` is called
- **THEN** it returns 16 `PresetSource::BuiltIn` presets of kind `ThemeKind::Color` in order (`kanagawa-wave`, `kanagawa-dragon`, `kanagawa-lotus`, `catppuccin-mocha`, `catppuccin-macchiato`, `catppuccin-latte`, `tokyo-night`, `tokyo-night-storm`, `gruvbox-dark`, `gruvbox-light`, `rose-pine`, `rose-pine-moon`, `nord`, `dracula`, `everforest-dark`, `one-dark`), each having empty `lines`, `title: None`, `"color"` plus `"dark"` or `"light"` tags, all 8 base/severity tokens (`fg`, `bg`, `muted`, `separator`, `info`, `success`, `warning`, `critical`), all 8 `WidgetCategory::id()` entries, and 12 canonical `widget_ids::*` entries (`agent_state`, `cwd`, `memory`, `git_status`, `git_worktree`, `model`, `context_window`, `context_bar`, `quota`, `cost`, `tokens`, `session_clock`)

#### Scenario: Exposing named palette constructors for Compound showcase reuse
- **WHEN** downstream catalog code requests `palette_kanagawa_wave()`, `palette_tokyo_night()`, or `palette_catppuccin_mocha()`
- **THEN** each helper returns the exact `ThemePalette` embedded in its corresponding `builtin_color_presets()` entry

### Requirement: Color palette contrast and adjacent-widget visual distinctness
Every built-in `Color` palette SHALL pair authentic upstream RGB surface (`bg`) and foreground (`fg`) colors matching its `"dark"` or `"light"` polarity, achieve readable truecolor WCAG relative-luminance contrast against `palette.bg` for primary `fg` and severity accents, and assign distinct accents to adjacent same-line widgets (`cwd` vs `memory`, `git_status` vs `git_worktree`, `model` vs `context_window`, and `quota` vs `cost`).

#### Scenario: Verifying polarity, WCAG contrast, and adjacent-widget distinctness across all 16 palettes
- **WHEN** palette invariant tests evaluate all 16 entries from `builtin_color_presets()`
- **THEN** every `"dark"` theme has dark `bg` relative luminance (`< 0.15`) and lighter `fg`, every `"light"` theme (`kanagawa-lotus`, `catppuccin-latte`, `gruvbox-light`) has light `bg` relative luminance (`> 0.65`) and darker `fg`, primary `fg` achieves at least `4.5:1` contrast against `bg`, severity accents (`info`, `success`, `warning`, `critical`) achieve at least `3.0:1` contrast against `bg`, and adjacent widget pairs (`cwd`/`memory`, `git_status`/`git_worktree`, `model`/`context_window`, `quota`/`cost`) resolve to distinct colors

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
