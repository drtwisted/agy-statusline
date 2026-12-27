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
`builtin_presets()` SHALL expose `powerline` as a `ThemeKind::Layout` preset using chained Powerline transitions (`cap_join: CapJoinMode::Chained`, `end_cap: "\u{e0b0}"`, `default_padding: 1`, `default_separator: None`) without hardcoded per-widget `options.icon` or `bg`, and keep `nerd-font` as a `ThemeKind::Layout` preset with its legacy ID, `"nerd-font"` tag, `\u{e0b1}` separator, and explicit glyph options.

#### Scenario: Applying powerline or legacy nerd-font preserves an active Color theme palette
- **WHEN** `apply_preset` applies `kanagawa-wave` (`ThemeKind::Color`) and then applies `powerline` or `nerd-font` (`ThemeKind::Layout`) with default options
- **THEN** `lines` and layout globals update to the chosen layout while `globals.palette` remains `kanagawa-wave`'s palette, `powerline` uses `cap_join: Chained` with `end_cap: "\u{e0b0}"` and adapts to `palette.surface`/`surface_alt` without hardcoded `widget.bg` or `options.icon`, and `nerd-font` preserves its legacy explicit glyph options and `"nerd-font"` tag

### Requirement: Three curated Compound showcase pairings alongside high-contrast
`builtin_presets()` SHALL expose four `ThemeKind::Compound` presets (`high-contrast`, `kanagawa-powerline`, `tokyo-night-detailed`, and `catppuccin-compact`), where each showcase preset combines its named built-in layout (`powerline`, `detailed`, or `compact`) with its paired built-in color palette (`kanagawa-wave`, `tokyo-night`, or `catppuccin-mocha`) while keeping `high-contrast` unchanged.

#### Scenario: Applying each Compound showcase updates layout and palette atomically
- **WHEN** `apply_preset` applies `kanagawa-powerline`, `tokyo-night-detailed`, or `catppuccin-compact` onto a default config
- **THEN** `lines`, structural layout globals, and `globals.palette` update to the paired layout and palette in one call while `use_theme_bg`, `nerd_font`, `color_level`, `number_format`, and `_local` metadata stay unchanged

### Requirement: Downsampled Ansi256, Basic16, and None legibility across all built-in themes
Every built-in `Color` (16) and `Compound` (4) theme SHALL render cleanly across `Truecolor`, `Ansi256`, `Basic16`, and `None` under both `use_theme_bg: false` and `use_theme_bg: true`, preserving width/hit-test invariants, omitting SGR escapes under `None`, omitting `palette.bg` when `use_theme_bg: false`, and keeping downsampled `fg`, `info`, `success`, `warning`, and `critical` distinct from downsampled `palette.bg` at `Ansi256` and `Basic16`.

#### Scenario: Verifying multi-color-level downsampling and non-collapse across all 16 Color and 4 Compound themes
- **WHEN** every built-in `Color` preset (applied onto `default`) and every built-in `Compound` preset renders across `Truecolor`, `Ansi256`, `Basic16`, and `None` with both `use_theme_bg: false` and `use_theme_bg: true`
- **THEN** all display-width, plain-text, and `hit_test` invariants pass, `ColorLevel::None` emits zero ANSI SGR sequences, `use_theme_bg: false` omits `48;` background escapes for `Color` themes while `use_theme_bg: true` emits `palette.bg`, and for every palette-bearing theme its downsampled `fg`, `info`, `success`, `warning`, and `critical` tokens remain strictly distinct from its downsampled `palette.bg` at both `Ansi256` and `Basic16`

### Requirement: CLI preview compatibility and curated dark, light, and compound golden snapshots
`agy-statusline preview --preset <id>` SHALL exit 0 for every built-in preset ID across all three `ThemeKind`s (`Layout`, `Color`, and `Compound`), emitting ANSI color codes in styled mode and zero escapes under `--plain`, and the render engine golden snapshot suite SHALL lock down representative dark, light, `powerline`, and `Compound` showcase snapshots across `Truecolor`, `Ansi256`, and `Basic16` alongside the 6 preserved legacy snapshots.

#### Scenario: Running CLI preview across all 26 built-in preset IDs and checking curated golden snapshots
- **WHEN** `agy-statusline preview --scenario working --preset <id>` runs across every built-in preset ID (and with `--plain` on representative themes) and the golden snapshot suite runs on `powerline`, `kanagawa-wave`, `kanagawa-lotus`, `catppuccin-latte`, `gruvbox-light`, `kanagawa-powerline` (`Truecolor`, `Ansi256`, `Basic16`), `tokyo-night-detailed`, and `catppuccin-compact`
- **THEN** every CLI invocation exits 0 with non-empty output (`--plain` escape-free, color themes emitting SGR escapes without `--plain`), all 6 legacy golden snapshots remain unchanged, and every curated Wave 3 golden snapshot matches deterministically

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
