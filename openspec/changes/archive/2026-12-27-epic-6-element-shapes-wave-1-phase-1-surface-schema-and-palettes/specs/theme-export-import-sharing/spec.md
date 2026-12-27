## MODIFIED Requirements

### Requirement: Portable JSON theme serialization unified with Preset schema
`src/config/theme_share.rs` SHALL serialize standalone themes from an active `Config` (defaulting omitted `id`/`name` to `"custom-theme"` / `"Custom Theme"`) or an existing `Preset` into `.json` compatible with `<config-dir>/presets/*.json`, stripping `_local` and `PresetSource` while preserving `id`, `name`, `description`, `tags`, `kind`, `lines`, optional `title`, and `visual_globals` (including `capsule_fill`, `cap_join`, and palette `surface`/`surface_alt`).

#### Scenario: Round-tripping an active config with caps and center-mode via JSON
- **WHEN** a user exports an active configuration carrying custom `start_cap`, `end_cap`, `start_cap_fg`, `end_cap_fg`, `center_mode`, `capsule_fill`, `cap_join`, per-widget cap/separator overrides, `_local` metadata, and a `ThemePalette` (including `surface` and `surface_alt`) as portable `.json` and `agyt1z:`
- **THEN** the exported theme omits `_local` and `source`, preserves all visual globals, lines, and optional title, loads cleanly via `list_presets`, and round-trips identically on import

#### Scenario: Exporting a Color-kind theme omits lines and title
- **WHEN** a theme is exported with `ThemeKind::Color` from an active config or built-in `Color` preset
- **THEN** the serialized theme preserves `visual_globals` (including `palette.surface`, `palette.surface_alt`, and color globals) with empty `lines` and omitted `title`
