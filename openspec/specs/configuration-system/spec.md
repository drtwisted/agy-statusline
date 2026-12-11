# configuration-system Specification

## Purpose

Defines the versioned persistent configuration schema, cross-platform path resolution, migrations, symlink-preserving atomic saves, safe degraded-mode recovery, built-in and user presets, and portable import/export contract for `agy-statusline`.

## Requirements

### Requirement: Versioned configuration schema with lossless forward compatibility
The configuration system SHALL persist user settings as versioned JSON (`schemaVersion: 1`) covering multi-line status bar definitions (`lines`), per-widget instances (`type`, styling, number formatting, conditional hide rules, truncation priority, and typed/free-form `options`), a dedicated plain-text window `title` strip, and global overrides (`globals`), while preserving unknown fields for forward-compatible v2 extensions.

#### Scenario: Round-tripping a valid v1 configuration with unknown v2 fields
- **WHEN** a v1 `settings.json` containing unrecognized fields at the top level, line level, title level, or widget level (such as future `gradient`, `powerline`, or `custom_command` fields) is loaded and saved
- **THEN** all recognized v1 fields deserialize accurately and all unrecognized fields are preserved losslessly without deserialization errors

#### Scenario: Zero-config startup when no configuration file exists
- **WHEN** `agy-statusline` loads configuration and the resolved `settings.json` path does not exist on disk
- **THEN** the system returns the in-memory `default` configuration with healthy status without creating or modifying files on disk

### Requirement: Cross-platform configuration path resolution
The configuration system SHALL resolve the settings file path using deterministic precedence: explicit `--config <path>` override first, then the `AGY_STATUSLINE_CONFIG` environment variable, then `$XDG_CONFIG_HOME/agy-statusline/settings.json` when set, falling back to `~/.config/agy-statusline/settings.json` on Unix/macOS and `%APPDATA%\agy-statusline\settings.json` on Windows.

#### Scenario: Explicit CLI flag overrides environment and platform defaults
- **WHEN** both `--config /custom/settings.json` and `AGY_STATUSLINE_CONFIG=/env/settings.json` are supplied
- **THEN** the resolver selects `/custom/settings.json`

#### Scenario: Platform default when no overrides are set
- **WHEN** neither `--config` nor `AGY_STATUSLINE_CONFIG` nor `XDG_CONFIG_HOME` is set
- **THEN** the resolver selects `~/.config/agy-statusline/settings.json` on macOS/Linux and `%APPDATA%\agy-statusline\settings.json` on Windows

### Requirement: Schema versioning and backed-up migrations
The configuration system SHALL detect older configuration schema versions, execute registered migrations sequentially up to the current schema version, write a pre-migration backup of the original file before persisting migrated settings, and reject unsupported future schema versions into safe degraded mode.

#### Scenario: Migrating an older schema version with pre-migration backup
- **WHEN** a readable configuration file has a supported older `schemaVersion` (or legacy unversioned format)
- **THEN** the system backs up the original file on disk before persisting the migrated v1 configuration and returns a healthy migrated `Config`

#### Scenario: Encountering a newer unsupported schema version
- **WHEN** a configuration file declares a `schemaVersion` higher than the binary's supported schema version
- **THEN** the system leaves the file untouched on disk and enters safe degraded mode with a diagnostic identifying the unsupported version

### Requirement: Atomic symlink-preserving persistence
Saving a configuration file SHALL resolve any symlink chain to its real target path, write serialized JSON to a sibling temporary file in the target's parent directory, flush to disk, and atomically rename over the real target so dotfiles symlinks remain intact and partial writes never corrupt settings.

#### Scenario: Saving through a symlinked settings file
- **WHEN** `~/.config/agy-statusline/settings.json` is a symlink pointing to a dotfiles-managed target file and the user saves updated settings
- **THEN** the target file is atomically replaced with the new JSON and `~/.config/agy-statusline/settings.json` remains a symlink to that target

### Requirement: Safe degraded-mode recovery on invalid or unreadable configuration
When an existing configuration file cannot be read, parsed, or migrated, the system SHALL never overwrite the file on disk, SHALL fall back to the in-memory `default` configuration with structured diagnostic details, SHALL surface an ASCII-safe `[!CFG]` warning indicator for piped `statusLine` rendering (keeping `--title` clean), and SHALL require explicit overwrite confirmation plus a `.corrupt.<timestamp>.bak` backup before replacing the broken file.

#### Scenario: Malformed JSON during piped status line render
- **WHEN** `settings.json` contains malformed JSON during a piped `statusLine` load
- **THEN** the broken file on disk is untouched, the loader returns the in-memory `default` configuration marked as degraded with parse diagnostics, and the piped `statusLine` warning indicator `[!CFG]` is exposed for line 1 while `--title` remains unadorned

#### Scenario: Confirmed overwrite of a corrupt configuration file from the TUI
- **WHEN** a user explicitly confirms overwriting a degraded configuration file after viewing the diagnostic
- **THEN** the system copies the existing broken file to a `.corrupt.<timestamp>.bak` backup before atomically saving the new configuration

### Requirement: Built-in and user-defined preset catalog
The system SHALL embed six built-in presets (`default`, `minimal`, `compact`, `detailed`, `high-contrast`, and `nerd-font`) and SHALL scan `<config-dir>/presets/*.json` on demand to load user-defined presets while tolerating malformed user files via non-fatal diagnostics.

#### Scenario: Scanning user presets directory with one malformed preset file
- **WHEN** `<config-dir>/presets/` contains one valid user preset JSON file and one syntactically invalid JSON file
- **THEN** all six built-in presets and the valid user preset are returned cleanly while the invalid file is skipped and reported as a non-fatal diagnostic

### Requirement: Non-destructive preset application with title preservation notice
Applying a preset SHALL update status bar `lines` and visual `globals` in memory while preserving `title` and non-visual preferences (`color_level`, `number_format`, unrelated `extra`) by default, and SHALL emit a user-facing notice whenever a preset's paired window title strip was skipped unless title replacement was explicitly requested.

#### Scenario: Applying a preset with default options preserves window title and emits a notice
- **WHEN** a user applies the `detailed` preset without explicitly requesting title replacement
- **THEN** `lines` and visual `globals` update to the `detailed` preset, existing `title`, `color_level`, and `number_format` remain unchanged, and the result includes a user-facing notice explaining that the preset's paired window title strip was not applied unless requested

#### Scenario: Applying a preset with explicit title inclusion
- **WHEN** a user applies a preset with title inclusion explicitly enabled
- **THEN** the preset's `title` strip replaces the active configuration's `title` strip alongside its `lines` and visual `globals`

### Requirement: Portable configuration export and Replace vs. Merge import
The configuration system SHALL export portable versioned JSON stripping machine-local metadata, SHALL support both Replace and Merge import modes—where Merge follows RFC 7396 JSON Merge Patch semantics to distinguish omitted keys (untouched), explicit values (overwritten), and explicit `null` (reset to default)—and SHALL expose a pre-import safety inspection hook that flags future v2 `custom_command` (`D4`) entries before activation.

#### Scenario: Merge import distinguishes omitted keys, explicit defaults, and null resets
- **WHEN** a user imports a partial JSON snippet in Merge mode that omits `globals.default_separator`, sets `globals.global_bold` to `false`, and sets `globals.fg` to `null`
- **THEN** `globals.default_separator` keeps its existing value, `globals.global_bold` becomes `false`, and `globals.fg` resets to `None`

#### Scenario: Replace import replaces active configuration after validation
- **WHEN** a user imports a valid full configuration JSON in Replace mode
- **THEN** the imported JSON is validated and migrated to the current schema version and replaces the active configuration in full

#### Scenario: Pre-import safety inspection flags v2 custom command widgets
- **WHEN** an imported JSON payload contains a widget entry with `"type": "custom_command"`
- **THEN** the pre-import safety inspection returns a structured warning identifying the executable widget entry so callers can require explicit confirmation before activating it

### Requirement: Wave 2 atomic phase handoff decomposition
The Wave 2 investigation SHALL decompose its implementation into three atomic OpenSpec phase changes named `wave-2-phase-<number>-<phase-title>` covering core schema and defaults, persistence/migrations/recovery, and presets plus portable import/export.

#### Scenario: Reviewing scaffolded Wave 2 phase changes
- **WHEN** a developer inspects active OpenSpec changes after Wave 2 investigation completes
- **THEN** `wave-2-phase-1-config-schema-and-defaults`, `wave-2-phase-2-persistence-migrations-and-recovery`, and `wave-2-phase-3-presets-and-import-export` exist as proposal-only handoff changes linked to `wave-2-configuration-system`
