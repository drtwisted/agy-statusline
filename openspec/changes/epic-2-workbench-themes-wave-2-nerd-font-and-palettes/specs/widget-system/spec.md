# Spec Delta

## ADDED Requirements

### Requirement: Canonical default Nerd Font widget icons with explicit suppression and enriched presets
`Widget` SHALL provide `default_nerd_icon` (default `None`) and `RenderEvalOptions` SHALL carry `nerd_font: bool` (default `false`); built-in widgets SHALL return BMP PUA icons across the 28 icon-bearing widgets, `push_icon_prefix` SHALL treat `options.icon = ""` as explicit suppression and omitted `options.icon` as fallback when active and non-raw, `render_title` SHALL pin `nerd_font: false`, and `ICON_OPTION` SHALL add BMP Nerd Font presets.

#### Scenario: Auditing default_nerd_icon coverage and 1-cell BMP width across all 33 built-in widgets
- **WHEN** the default widget registry is queried across all 33 canonical widget IDs
- **THEN** exactly 28 icon-bearing widgets return a non-empty BMP PUA (`U+E000..=U+F8FF`) glyph measuring display width `1`, and `context_bar`, `custom_text`, `custom_symbol`, `separator`, and `flex_spacer` return `None`

#### Scenario: Enforcing options.icon precedence, explicit empty suppression, agent_state indicator dedup, and title safeguard
- **WHEN** an icon-bearing widget (including `agent_state` and `cwd`) renders with `eval.nerd_font = true` under omitted `options.icon`, `options.icon = ""`, `options.icon = "*"`, `raw = true`, and via `render_title`
- **THEN** omitted `options.icon` emits `default_nerd_icon` (and suppresses `agent_state`'s ASCII indicator unless `options.show_indicator` is set), `options.icon = ""` emits no icon, `options.icon = "*"` emits `"*"`, `raw = true` suppresses all icons, and `render_title` does not emit automatic Nerd Font icons
