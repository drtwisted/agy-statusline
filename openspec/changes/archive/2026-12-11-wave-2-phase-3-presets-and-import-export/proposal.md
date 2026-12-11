# Proposal

## Why

Users need immediate starter layouts (including a dedicated Nerd Font option and custom user preset files) plus safe, portable sharing of configurations across machines without accidentally wiping custom window titles, terminal color preferences, or executing untrusted v2 custom commands.

## What Changes

- Implement built-in and user presets (`F4`) in `src/config/presets.rs`:
  - Embed 6 validated built-in presets: `default`, `minimal`, `compact`, `detailed`, `high-contrast`, and `nerd-font` (tagged `"nerd-font"`).
  - Scan `<config-dir>/presets/*.json` on demand alongside built-ins (`PresetSource::{BuiltIn, User { path }}`), allowing user presets to extend or override built-in IDs while tolerating malformed user preset files via non-fatal `PresetDiagnostic` entries.
  - Implement pure in-memory `apply_preset(&Config, &Preset, PresetApplyOptions)` returning `PresetApplyResult { config, notices }`: updates `lines` and visual `globals`, preserves `color_level`, `number_format`, and unrelated `extra` (unless `FullReset`), and **preserves `title` by default unless `include_title: true` is explicitly requested**, emitting a structured `PresetNotice::TitlePreserved` user-facing note whenever a preset's paired title strip was skipped.
- Implement portable export and Replace vs. Merge import (`F6`) in `src/config/transfer.rs` and re-export from `src/config/mod.rs`:
  - `export_portable(&Config)` emitting clean, pretty-printed versioned JSON stripped of machine-local metadata.
  - `import_config(&Config, &str, ImportMode)` supporting `ImportMode::Replace` (validated/migrated full replacement) and `ImportMode::Merge` using RFC 7396 JSON Merge Patch on raw `serde_json::Value` (omitted keys untouched, explicit values overwritten even when equal to defaults, explicit `null` resets field to default/`None`, arrays replaced wholesale when present).
  - Pre-import safety inspection hook (`inspect_import_safety`) scanning imported widgets for v2 `custom_command` (`D4`) entries and returning structured `ImportSafetyWarning` items so CLI/TUI callers can require confirmation before activation.
- Add unit and integration tests covering all 6 built-in presets, user preset scanning (valid, override, malformed tolerance), `apply_preset` title-preservation notice vs. `include_title: true`, portable export, Replace vs. RFC 7396 Merge edge cases, and `custom_command` safety warnings.

## Capabilities

### New Capabilities
- `config-presets-and-import-export`: Embedded and user-directory presets with default title preservation notices (`F4`), plus portable export, Replace/RFC 7396 Merge import (`F6`), and v2 `custom_command` safety inspection hooks.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-2-configuration-system/`.
- Depends on: `wave-2-phase-1-config-schema-and-defaults`, `wave-2-phase-2-persistence-migrations-and-recovery`.
- Consumed by: Wave 7 (CLI utility subcommands) and Wave 8 (Interactive Workbench TUI Themes tab, live preset preview/apply with title notice, and Import/Export dialog).
