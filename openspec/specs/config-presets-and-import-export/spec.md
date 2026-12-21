# config-presets-and-import-export Specification

## Purpose

Defines the embedded built-in and user-directory preset catalog (`F4`), non-destructive preset application with default window-title preservation notices, portable JSON export, Replace vs. RFC 7396 Merge import (`F6`), and pre-import safety inspection hooks for v2 custom commands (`D4`).

## Requirements

### Requirement: Categorized built-in Layout, Color, and Compound preset catalog
The presets module SHALL embed 26 validated built-in presets in deterministic order grouped by `ThemeKind`—six `Layout`, sixteen `Color` (led by Kanagawa Wave/Dragon/Lotus and curated Linux/dev palettes), and four `Compound` (`high-contrast` plus three showcase pairings)—using canonical v1 widget identifiers while preserving all legacy preset IDs and user override semantics.

#### Scenario: Listing built-in presets without any user presets directory
- **WHEN** the preset catalog is loaded with no user presets directory present
- **THEN** all 26 built-in presets are returned in deterministic `Layout -> Color -> Compound` order (`default`, `minimal`, `compact`, `detailed`, `powerline`, `nerd-font`; the 16 canonical `Color` themes; and `high-contrast`, `kanagawa-powerline`, `tokyo-night-detailed`, `catppuccin-compact`) with `PresetSource::BuiltIn`, valid canonical widget IDs, ASCII-safe first four layouts, and `"nerd-font"` tagged on the `nerd-font` preset

#### Scenario: Preserving legacy preset IDs and user presets directory overrides
- **WHEN** `<config-dir>/presets/` defines a user override for a built-in ID (such as `minimal.json` or `kanagawa-wave.json`) alongside a new user preset
- **THEN** all legacy built-in IDs (`default`, `minimal`, `compact`, `detailed`, `high-contrast`, `nerd-font`) remain addressable via `PresetCatalog::get`, overridden IDs resolve to `PresetSource::User` in-place, and new user presets append sorted by ID

### Requirement: Fault-tolerant user presets directory scanning
The preset catalog loader SHALL scan `<config-dir>/presets/*.json` on demand alongside built-in presets, allowing user presets to add new IDs or override built-in IDs with `PresetSource::User`, ignoring non-`.json` entries, and skipping malformed `.json` files via non-fatal diagnostics.

#### Scenario: Loading valid user presets, overriding a built-in, and tolerating malformed JSON
- **WHEN** `<config-dir>/presets/` contains a new `my-theme.json`, an override `minimal.json`, a `notes.txt` file, and a broken `bad.json` file
- **THEN** the catalog includes `my-theme` and the overridden `minimal` with `PresetSource::User`, ignores `notes.txt`, keeps all other built-in presets intact, and records one non-fatal diagnostic for `bad.json`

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

### Requirement: Portable configuration JSON export
`export_portable` SHALL serialize a `Config` into deterministic, pretty-printed versioned JSON (`schemaVersion: 1`) stripped of any reserved machine-local metadata so the output can be safely shared across machines.

#### Scenario: Exporting a configuration produces clean portable versioned JSON
- **WHEN** `export_portable` serializes a configuration (including one containing reserved `_local` machine-local metadata in `extra`)
- **THEN** the exported JSON contains `"schemaVersion": 1` and all portable fields while omitting reserved `_local` machine-local metadata

### Requirement: Replace and RFC 7396 Merge configuration import
`import_config` SHALL migrate legacy v0 payloads and reject unsupported future schema versions before applying either `Replace` mode (validating and replacing the full configuration) or `Merge` mode using RFC 7396 JSON Merge Patch semantics (omitted keys untouched, explicit values overwritten even when equal to defaults, explicit `null` resetting optional or defaulted fields, and arrays replaced wholesale when present).

#### Scenario: Merge import distinguishes omitted keys, explicit defaults, and null resets
- **WHEN** `import_config` runs in `Merge` mode with a partial JSON object that omits `globals.default_separator`, sets `globals.global_bold` to `false`, sets `globals.fg` to `null`, and omits `lines`
- **THEN** `globals.default_separator` and `lines` remain unchanged, `globals.global_bold` becomes `false`, and `globals.fg` resets to `None`

#### Scenario: Replace import replaces active configuration and migrates legacy v0 input
- **WHEN** `import_config` runs in `Replace` mode with a valid legacy unversioned JSON payload
- **THEN** the payload is migrated to `schemaVersion: 1` and replaces the active configuration in full

### Requirement: Pre-import safety inspection hook for v2 custom command widgets
The import subsystem SHALL inspect parsed JSON payloads for future v2 `custom_command` (`D4`) widget entries or top-level `custom_commands` definitions and return structured safety warnings so CLI and TUI callers can require explicit confirmation before activating executable entries.

#### Scenario: Detecting custom_command widgets in an imported payload
- **WHEN** an imported JSON payload contains a widget with `"type": "custom_command"` inside `lines` or `title.widgets` (or a top-level `"custom_commands"` entry)
- **THEN** `inspect_import_safety` and `import_config` surface structured `ImportSafetyWarning` entries locating each executable entry

### Requirement: ThemeKind discriminator and color-only user presets
`Preset` SHALL carry a `kind: ThemeKind` (`layout`, `color`, or `compound`) field and `PresetCatalog` SHALL support filtering by `ThemeKind`. User preset files in `<config-dir>/presets/*.json` SHALL default omitted `"kind"` to `compound`, allow `"kind": "color"` presets to omit `"lines"`, and accept `"palette"` either at top level or nested under `"visual_globals"`/`"globals"`.

#### Scenario: Loading legacy compound user presets and color-only user presets
- **WHEN** `<config-dir>/presets/` contains a legacy `legacy.json` with `"lines"` and no `"kind"` alongside a `my-colors.json` with `"kind": "color"`, top-level `"palette"`, and no `"lines"`
- **THEN** `legacy` loads as `ThemeKind::Compound`, `my-colors` loads as `ThemeKind::Color` with its `ThemePalette` populated, and `PresetCatalog::by_kind(ThemeKind::Color)` includes `my-colors`
