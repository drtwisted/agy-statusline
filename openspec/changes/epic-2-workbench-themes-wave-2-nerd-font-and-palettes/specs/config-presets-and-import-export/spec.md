# Spec Delta

## MODIFIED Requirements

### Requirement: Non-destructive preset application with default title preservation notice
`apply_preset` SHALL transform a configuration purely in memory using `PresetApplyScope` and `Preset.kind` (`layout` updates lines and layout globals while keeping active colors; `color` updates palette and color globals while keeping lines, title, and layout globals; `compound` updates both), preserving `color_level`, `number_format`, `nerd_font`, `use_theme_bg`, and `extra` unless `FullReset`, and keeping `title` by default with a `TitlePreserved` notice when a paired title strip is skipped.

#### Scenario: Applying a preset with default options preserves window title and emits notice
- **WHEN** `apply_preset` applies `detailed` (`ThemeKind::Layout`) to a config with an active `globals.palette`, custom `title`, `color_level`, `number_format`, `use_theme_bg`, and `nerd_font` using default options (`include_title: false`)
- **THEN** `lines` and structural layout globals match `detailed`, `globals.palette`, `globals.fg`, `globals.bg`, `globals.use_theme_bg`, `globals.nerd_font`, `title`, `color_level`, and `number_format` stay unchanged, and `notices` contains a `TitlePreserved` notice explaining that the preset's window title strip was skipped unless requested

#### Scenario: Applying a color preset preserves widget lines and title without skip notice
- **WHEN** `apply_preset` applies a `color` preset (carrying `palette` and `title: None`) to a config with custom `lines`, `title`, `default_separator`, and `default_padding` using default options
- **THEN** `globals.palette` and color globals update from the preset, `lines`, `title`, structural globals, `use_theme_bg`, `nerd_font`, `color_level`, and `number_format` remain unchanged, and `notices` is empty

#### Scenario: Applying a preset with explicit title inclusion replaces title without skip notice
- **WHEN** `apply_preset` applies a `layout` or `compound` preset carrying a paired `title` with `include_title: true`
- **THEN** `title` is replaced by the preset's paired title strip and no `TitlePreserved` notice is emitted

## ADDED Requirements

### Requirement: ThemeKind discriminator and color-only user presets
`Preset` SHALL carry a `kind: ThemeKind` (`layout`, `color`, or `compound`) field and `PresetCatalog` SHALL support filtering by `ThemeKind`. User preset files in `<config-dir>/presets/*.json` SHALL default omitted `"kind"` to `compound`, allow `"kind": "color"` presets to omit `"lines"`, and accept `"palette"` either at top level or nested under `"visual_globals"`/`"globals"`.

#### Scenario: Loading legacy compound user presets and color-only user presets
- **WHEN** `<config-dir>/presets/` contains a legacy `legacy.json` with `"lines"` and no `"kind"` alongside a `my-colors.json` with `"kind": "color"`, top-level `"palette"`, and no `"lines"`
- **THEN** `legacy` loads as `ThemeKind::Compound`, `my-colors` loads as `ThemeKind::Color` with its `ThemePalette` populated, and `PresetCatalog::by_kind(ThemeKind::Color)` includes `my-colors`
