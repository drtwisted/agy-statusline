# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: Six embedded built-in presets including Nerd Font`
- TO: `### Requirement: Categorized built-in Layout, Color, and Compound preset catalog`

## MODIFIED Requirements

### Requirement: Categorized built-in Layout, Color, and Compound preset catalog
The presets module SHALL embed 26 validated built-in presets in deterministic order grouped by `ThemeKind`—six `Layout`, sixteen `Color` (led by Kanagawa Wave/Dragon/Lotus and curated Linux/dev palettes), and four `Compound` (`high-contrast` plus three showcase pairings)—using canonical v1 widget identifiers while preserving all legacy preset IDs and user override semantics.

#### Scenario: Listing built-in presets without any user presets directory
- **WHEN** the preset catalog is loaded with no user presets directory present
- **THEN** all 26 built-in presets are returned in deterministic `Layout -> Color -> Compound` order (`default`, `minimal`, `compact`, `detailed`, `powerline`, `nerd-font`; the 16 canonical `Color` themes; and `high-contrast`, `kanagawa-powerline`, `tokyo-night-detailed`, `catppuccin-compact`) with `PresetSource::BuiltIn`, valid canonical widget IDs, ASCII-safe first four layouts, and `"nerd-font"` tagged on the `nerd-font` preset

#### Scenario: Preserving legacy preset IDs and user presets directory overrides
- **WHEN** `<config-dir>/presets/` defines a user override for a built-in ID (such as `minimal.json` or `kanagawa-wave.json`) alongside a new user preset
- **THEN** all legacy built-in IDs (`default`, `minimal`, `compact`, `detailed`, `high-contrast`, `nerd-font`) remain addressable via `PresetCatalog::get`, overridden IDs resolve to `PresetSource::User` in-place, and new user presets append sorted by ID
