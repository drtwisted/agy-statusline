## MODIFIED Requirements

### Requirement: Per-widget semantic color palette and terminal-transparent background control
`GlobalConfig` SHALL support an optional `ThemePalette` (`fg`, `bg`, `surface`, `surface_alt`, `muted`, `separator`, `info`, `success`, `warning`, `critical`, `categories`, and `widgets`) and a `use_theme_bg` boolean defaulting to `false` under `schemaVersion: 1`, so color themes supply both outer bar canvas (`bg`) and elevated capsule fills (`surface`, `surface_alt`) while terminals default to transparent outer bars until opted in.

#### Scenario: Preserving terminal transparency by default and enabling theme surface background on opt-in
- **WHEN** a configuration with `globals.palette` containing `bg: Some("#1f1f28")` renders with default `globals.use_theme_bg == false` versus `globals.use_theme_bg == true`
- **THEN** `use_theme_bg == false` omits `palette.bg` from widget and separator backgrounds (preserving terminal transparency unless explicit `instance.bg`, `globals.bg`, or active capsule surface fill applies), whereas `use_theme_bg == true` applies `palette.bg` across the outer bar canvas and separators

#### Scenario: Round-tripping GlobalConfig with palette, use_theme_bg, and nerd_font under schemaVersion 1
- **WHEN** a `Config` specifying `globals.palette` (including `surface` and `surface_alt`), `globals.use_theme_bg`, and `globals.nerd_font` is serialized, exported via `export_portable`, and deserialized back alongside legacy `schemaVersion: 1` configs omitting those keys
- **THEN** all fields round-trip losslessly under `schemaVersion: 1` and legacy configs deserialize cleanly with `palette: None` (or `surface: None`, `surface_alt: None`), `use_theme_bg: false`, and `nerd_font: NerdFontMode::Auto`

#### Scenario: Verifying surface and surface_alt contrast across all 16 built-in Color palettes
- **WHEN** all 16 built-in `ThemeKind::Color` palettes are inspected for `bg`, `surface`, and `surface_alt`
- **THEN** every palette defines distinct RGB `bg`, `surface`, and `surface_alt` colors, `palette.fg` meets at least `4.5:1` WCAG contrast against both `surface` and `surface_alt`, and all severity and widget accent tokens meet at least `3.0:1` WCAG contrast against both `surface` and `surface_alt`

### Requirement: VisualGlobals propagation of caps, center_mode, and cap colors across ThemeKind presets
`VisualGlobals` SHALL include `start_cap`, `end_cap`, `center_mode`, `capsule_fill`, `cap_join`, `start_cap_fg`, and `end_cap_fg`, applying structural geometry (`start_cap`, `end_cap`, `center_mode`, `capsule_fill`, `cap_join`) in `ThemeKind::Layout`, color/palette fields (including `surface`, `surface_alt`, `start_cap_fg`, `end_cap_fg`) in `ThemeKind::Color`, and both in `ThemeKind::Compound` while preserving terminal preferences (`use_theme_bg`, `nerd_font`, `color_level`, `number_format`).

#### Scenario: Orthogonal Layout and Color preset composition preserves caps and cap colors
- **WHEN** a `ThemeKind::Layout` preset with `start_cap`, `end_cap`, `center_mode`, `capsule_fill`, and `cap_join` is applied alongside a `ThemeKind::Color` preset with `palette` (including `surface` and `surface_alt`) and cap color overrides
- **THEN** applying the `Layout` preset updates `start_cap`, `end_cap`, `center_mode`, `capsule_fill`, and `cap_join` without clobbering active colors, and applying the `Color` preset updates `palette` (including `surface` and `surface_alt`) and cap color overrides without clobbering active caps, `capsule_fill`, `cap_join`, or `center_mode`
