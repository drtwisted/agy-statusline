# Spec Delta

## Purpose

Defines the Wave 3 contract for the built-in 26-theme catalog (`6 Layout`, `16 Color` led by Kanagawa Wave/Dragon/Lotus and curated Linux/dev palettes, and `4 Compound` themes), authentic per-widget and surface palette tokens, legacy preset ID compatibility, multi-color-level downsampling legibility, and the three-phase Tier 3 decomposition of `epic-2-workbench-themes-wave-3-color-theme-catalog`.

## ADDED Requirements

### Requirement: Sixteen canonical Linux and developer Color themes
The catalog SHALL embed 16 built-in `ThemeKind::Color` presets spanning Kanagawa (Wave, Dragon, Lotus), Catppuccin, Tokyo Night, Gruvbox, Rose Pine, Nord, Dracula, Everforest, and One Dark, each declaring empty `lines`, `title: None`, a `"dark"` or `"light"` polarity tag, and a complete `ThemePalette` covering all 8 base/severity tokens, all 8 canonical `WidgetCategory` IDs, and targeted per-widget accents.

#### Scenario: Verifying all sixteen built-in Color themes and their palette completeness
- **WHEN** `builtin_presets()` is filtered with `ThemeKind::Color`
- **THEN** all 16 canonical Color theme IDs (`kanagawa-wave`, `kanagawa-dragon`, `kanagawa-lotus`, `catppuccin-mocha`, `catppuccin-macchiato`, `catppuccin-latte`, `tokyo-night`, `tokyo-night-storm`, `gruvbox-dark`, `gruvbox-light`, `rose-pine`, `rose-pine-moon`, `nord`, `dracula`, `everforest-dark`, `one-dark`) appear in deterministic order, each with `lines.is_empty()`, `title.is_none()`, all 8 base/severity tokens (`fg`, `bg`, `muted`, `separator`, `info`, `success`, `warning`, `critical`), all 8 canonical `WidgetCategory::id()` keys, 12 targeted per-widget accents, and accurate `"dark"` or `"light"` tags

#### Scenario: Preserving terminal transparency by default with authentic surface backgrounds on opt-in
- **WHEN** any built-in `Color` theme (dark or light, including `kanagawa-wave` and `kanagawa-lotus`) is applied to a default config and rendered with `use_theme_bg: false` versus `use_theme_bg: true`
- **THEN** `use_theme_bg: false` emits foreground palette accents without background fill, while `use_theme_bg: true` emits the theme's authentic upstream `palette.bg` across widgets and separators

### Requirement: Reclassified Layout presets including powerline and legacy nerd-font compatibility
The catalog SHALL provide six `ThemeKind::Layout` presets in deterministic order (`default`, `minimal`, `compact`, `detailed`, `powerline`, `nerd-font`), where `powerline` provides a single-line Powerline `\u{e0b1}` separator layout without hardcoded per-widget `options.icon`, and `nerd-font` preserves its legacy ID, `"nerd-font"` tag, Powerline separator, and explicit glyph options while composing orthogonally with any active `Color` palette.

#### Scenario: Applying powerline or legacy nerd-font preserves an active Color palette
- **WHEN** a user applies `kanagawa-wave` (`ThemeKind::Color`) followed by `powerline` or `nerd-font` (`ThemeKind::Layout`) with default apply options
- **THEN** `lines` and structural layout globals update to the selected layout, `globals.palette` remains `kanagawa-wave`'s palette, `powerline` omits hardcoded per-widget `options.icon`, and `nerd-font` retains its legacy `"nerd-font"` tag and explicit glyph options

### Requirement: Curated Compound showcase presets alongside high-contrast
The catalog SHALL provide four `ThemeKind::Compound` presets (`high-contrast`, `kanagawa-powerline`, `tokyo-night-detailed`, and `catppuccin-compact`), where `high-contrast` preserves its Basic-16 bold accessibility contract and each showcase preset combines its named built-in layout with its paired built-in color palette in a single apply step.

#### Scenario: Applying a Compound showcase sets both layout and palette atomically
- **WHEN** `apply_preset` applies `kanagawa-powerline`, `tokyo-night-detailed`, or `catppuccin-compact` onto a default configuration
- **THEN** both `lines` (plus layout globals) and `globals.palette` update to the paired layout and color theme in a single operation while preserving `use_theme_bg`, `nerd_font`, `color_level`, `number_format`, and `_local` metadata

### Requirement: Multi-color-level downsampling legibility and CLI preview compatibility
Every built-in `Color` and `Compound` theme SHALL render cleanly across `Truecolor`, `Ansi256`, `Basic16`, and `None` color levels without width drift or foreground/background collapse against its surface `palette.bg`, and `agy-statusline preview --preset <id>` SHALL resolve every built-in `Layout`, `Color`, and `Compound` theme ID cleanly.

#### Scenario: Rendering built-in Color and Compound themes across all color levels and CLI preview
- **WHEN** built-in themes (including dark and light palettes such as `kanagawa-wave`, `kanagawa-lotus`, `catppuccin-mocha`, `catppuccin-latte`, `gruvbox-light`, `tokyo-night-detailed`, and `nerd-font`) render across `Truecolor`, `Ansi256`, `Basic16`, and `None`, and are invoked via `agy-statusline preview --preset <id>`
- **THEN** ANSI output strips cleanly to plain text with exact display-width invariants, foreground tokens remain distinct from `palette.bg` after downsampling, `ColorLevel::None` emits zero SGR escapes, and `preview --preset <id>` exits 0 for every built-in ID

### Requirement: Wave 3 three-phase atomic decomposition
The Wave 3 investigation SHALL decompose implementation into three sequential, independently verifiable Tier 3 phase handoffs carrying the full parent wave prefix: `epic-2-workbench-themes-wave-3-phase-1-color-theme-palettes`, `epic-2-workbench-themes-wave-3-phase-2-layouts-compounds-and-catalog`, and `epic-2-workbench-themes-wave-3-phase-3-downsampling-cli-and-snapshots`.

#### Scenario: Verifying Wave 3 phase handoff scaffolding
- **WHEN** Wave 3 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase changes exist under `openspec/changes/` with `proposal` done, `isPlanningComplete: false`, and concrete file/test verification scopes tied back to `epic-2-workbench-themes-wave-3-color-theme-catalog`
