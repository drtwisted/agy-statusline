# config-presets-and-import-export Specification

## Purpose

Defines the embedded built-in and user-directory preset catalog (`F4`), non-destructive preset application with default window-title preservation notices, portable JSON export, Replace vs. RFC 7396 Merge import (`F6`), and pre-import safety inspection hooks for v2 custom commands (`D4`).

## Requirements

### Requirement: Six embedded built-in presets including Nerd Font
The presets module SHALL embed six validated built-in presets (`default`, `minimal`, `compact`, `detailed`, `high-contrast`, and `nerd-font`) using canonical v1 widget identifiers, with the first five using ASCII/standard-Unicode-safe separators and `nerd-font` explicitly tagged `"nerd-font"` with Nerd Font glyph options.

#### Scenario: Listing built-in presets without any user presets directory
- **WHEN** the preset catalog is loaded with no user presets directory present
- **THEN** all six built-in presets (`default`, `minimal`, `compact`, `detailed`, `high-contrast`, `nerd-font`) are returned in deterministic order with `PresetSource::BuiltIn`, valid widget configurations, and `"nerd-font"` tagged on the `nerd-font` preset

### Requirement: Fault-tolerant user presets directory scanning
The preset catalog loader SHALL scan `<config-dir>/presets/*.json` on demand alongside built-in presets, allowing user presets to add new IDs or override built-in IDs with `PresetSource::User`, ignoring non-`.json` entries, and skipping malformed `.json` files via non-fatal diagnostics.

#### Scenario: Loading valid user presets, overriding a built-in, and tolerating malformed JSON
- **WHEN** `<config-dir>/presets/` contains a new `my-theme.json`, an override `minimal.json`, a `notes.txt` file, and a broken `bad.json` file
- **THEN** the catalog includes `my-theme` and the overridden `minimal` with `PresetSource::User`, ignores `notes.txt`, keeps all other built-in presets intact, and records one non-fatal diagnostic for `bad.json`

### Requirement: Non-destructive preset application with default title preservation notice
`apply_preset` SHALL transform a configuration purely in memory without touching disk, updating `lines` (for layout scopes) and visual `globals` while preserving `color_level`, `number_format`, and unrelated `extra` (unless `FullReset`), and SHALL preserve `title` by default unless `include_title` is explicitly enabled, emitting a user-facing `TitlePreserved` notice whenever a preset's paired title strip was skipped.

#### Scenario: Applying a preset with default options preserves window title and emits notice
- **WHEN** `apply_preset` applies `detailed` to a config with custom `title`, `color_level`, and `number_format` using default options (`include_title: false`)
- **THEN** `lines` and visual `globals` match `detailed`, `title`, `color_level`, and `number_format` stay unchanged, and `notices` contains a `TitlePreserved` notice explaining that the preset's window title strip was skipped unless requested

#### Scenario: Applying a preset with explicit title inclusion replaces title without skip notice
- **WHEN** `apply_preset` applies `detailed` with `include_title: true`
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
