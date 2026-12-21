# Spec Delta

## ADDED Requirements

### Requirement: ThemePalette, use_theme_bg, and NerdFontMode under schemaVersion 1
`GlobalConfig` SHALL support backward-compatible `nerd_font` (`auto` default, `on`, `off`), `use_theme_bg` (boolean defaulting to `false`), and optional `palette` (`ThemePalette` with optional `fg`, `bg`, `muted`, `separator`, `info`, `success`, `warning`, `critical`, `categories`, and `widgets` color maps) fields serialized in `snake_case` under `schemaVersion: 1` while preserving lossless `extra` field round-tripping and legacy config deserialization.

#### Scenario: Deserializing legacy schemaVersion 1 configs without palette or nerd_font fields
- **WHEN** an existing `schemaVersion: 1` JSON configuration omits `globals.palette`, `globals.use_theme_bg`, and `globals.nerd_font`
- **THEN** deserialization succeeds with `globals.palette == None`, `globals.use_theme_bg == false`, and `globals.nerd_font == NerdFontMode::Auto`, and `Config::default()` omits `"palette"` during serialization

#### Scenario: Round-tripping GlobalConfig with full ThemePalette, use_theme_bg, and nerd_font
- **WHEN** a `Config` containing a populated `ThemePalette` (base tokens, severity colors, category accents keyed by `WidgetCategory::id()`, and widget accents keyed by `widget_ids::*`), `use_theme_bg: true`, and `nerd_font: NerdFontMode::On` is serialized to JSON and deserialized back
- **THEN** `"schemaVersion"` remains `1`, all `ThemePalette` entries and `GlobalConfig` fields round-trip identically, and invalid `ColorSpec` values inside `palette` fail deserialization cleanly

#### Scenario: Exporting portable JSON preserves palette, use_theme_bg, and nerd_font
- **WHEN** `export_portable` serializes a `Config` with `globals.palette`, `globals.use_theme_bg: true`, `globals.nerd_font: NerdFontMode::On`, and `_local` metadata
- **THEN** the exported JSON strips `_local` while preserving `globals.palette`, `globals.use_theme_bg`, and `globals.nerd_font`, and `import_config` round-trips them cleanly
