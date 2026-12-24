## ADDED Requirements

### Requirement: VisualGlobals propagation of caps, center_mode, and cap colors across ThemeKind presets
`VisualGlobals` SHALL include `start_cap`, `end_cap`, `center_mode`, `start_cap_fg`, and `end_cap_fg`, applying structural cap geometry (`start_cap`, `end_cap`, `center_mode`) in `ThemeKind::Layout`, cap color overrides (`start_cap_fg`, `end_cap_fg`) in `ThemeKind::Color`, and both in `ThemeKind::Compound` while preserving terminal preferences (`use_theme_bg`, `nerd_font`, `color_level`, `number_format`).

#### Scenario: Orthogonal Layout and Color preset composition preserves caps and cap colors
- **WHEN** a `ThemeKind::Layout` preset with `start_cap`, `end_cap`, and `center_mode` is applied alongside a `ThemeKind::Color` preset with `palette` and cap color overrides
- **THEN** applying the `Layout` preset updates `start_cap`, `end_cap`, and `center_mode` without clobbering active colors, and applying the `Color` preset updates `palette` and cap color overrides without clobbering active caps or `center_mode`
