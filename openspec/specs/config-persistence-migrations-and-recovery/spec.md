# config-persistence-migrations-and-recovery Specification

## Purpose

Defines cross-platform configuration path resolution, backed-up schema version migrations, symlink-preserving atomic saves, and Safe Config Recovery (`F8`) for `agy-statusline`.

## Requirements

### Requirement: Cross-platform configuration and presets path resolution
The configuration loader SHALL resolve the active settings path using strict precedence—explicit CLI `--config` path first, then `AGY_STATUSLINE_CONFIG`, then `$XDG_CONFIG_HOME/agy-statusline/settings.json`, then platform fallback (`~/.config/agy-statusline/settings.json` on Unix/macOS and `%APPDATA%\agy-statusline\settings.json` on Windows)—and SHALL derive the sibling `presets` directory from the resolved config file's parent directory.

#### Scenario: Explicit CLI path takes precedence over environment variables
- **WHEN** an explicit `--config` path is provided alongside `AGY_STATUSLINE_CONFIG` and `XDG_CONFIG_HOME`
- **THEN** the resolver returns the explicit CLI path and derives `<explicit-parent>/presets` as the presets directory

#### Scenario: Environment and platform defaults when CLI override is absent
- **WHEN** no CLI override is given and `AGY_STATUSLINE_CONFIG` is unset or empty
- **THEN** the resolver selects `$XDG_CONFIG_HOME/agy-statusline/settings.json` when `XDG_CONFIG_HOME` is non-empty, otherwise `~/.config/agy-statusline/settings.json` on Unix/macOS or `%APPDATA%\agy-statusline\settings.json` on Windows

### Requirement: Sequential schema migrations with pre-migration backups
The migration runner SHALL inspect raw JSON `schemaVersion` before typed deserialization, migrate legacy unversioned or `v0` payloads to `schemaVersion: 1` (normalizing legacy array-of-arrays `lines` into `LineConfig` objects while preserving all other fields), write a sibling pre-migration backup before persisting upgraded on-disk files, and reject future versions (`schemaVersion > 1`) without mutating disk.

#### Scenario: Migrating a legacy unversioned file on disk
- **WHEN** an existing `settings.json` omits `schemaVersion` (or sets `"schemaVersion": 0`) and uses legacy `lines: [[...]]` syntax
- **THEN** the loader creates a pre-migration backup file (`settings.json.v0.bak` or timestamped sibling), atomically writes the migrated `schemaVersion: 1` file, and returns `ConfigStatus::Migrated` with the backup path

#### Scenario: Rejecting an unsupported future schema version
- **WHEN** an existing `settings.json` specifies `"schemaVersion": 99`
- **THEN** the file on disk remains unmodified and the loader returns in-memory defaults with `ConfigStatus::Degraded` identifying the unsupported schema version

### Requirement: Symlink-preserving atomic configuration persistence
Saving a configuration SHALL resolve symlink chains (including relative and dangling symlinks, bounded against cycles) to their real destination path, write formatted JSON to a unique sibling temporary file in the destination directory, sync to disk, and atomically rename over the destination so symlinks remain intact.

#### Scenario: Saving through an existing symlink
- **WHEN** `settings.json` is a symlink pointing to a target file in another directory and `save_config` runs
- **THEN** the target file receives the updated JSON atomically and `settings.json` remains a symlink to that target

#### Scenario: Saving through a dangling symlink
- **WHEN** `settings.json` is a symlink pointing to a not-yet-existing target file inside an existing directory and `save_config` runs
- **THEN** the target file is created atomically at the symlink destination and `settings.json` remains a symlink pointing to it

### Requirement: Non-destructive Safe Config Recovery on invalid or unreadable files
When an existing configuration file cannot be read, parsed, or validated, the loader SHALL never overwrite or delete the file on disk, SHALL fall back to in-memory `Config::default()`, SHALL expose `ConfigStatus::Degraded` containing structured diagnostics and the ASCII-safe `[!CFG]` piped status line warning badge (leaving `--title` clean), and SHALL flag `requires_overwrite_confirmation = true`.

#### Scenario: Loading malformed JSON leaves disk untouched and enters degraded mode
- **WHEN** `settings.json` exists on disk with truncated or invalid JSON
- **THEN** `load_config` leaves the file bytes unchanged, returns `Config::default()` with `ConfigStatus::Degraded`, sets `requires_overwrite_confirmation = true`, and exposes `"[!CFG]"` as the piped status line badge

#### Scenario: Missing configuration file enters healthy zero-config mode
- **WHEN** `settings.json` does not exist on disk
- **THEN** `load_config` returns `Config::default()` with `ConfigStatus::DefaultNewFile` and creates no files on disk

### Requirement: Guarded overwrite with corrupt backup on confirmed save
Saving over an existing unreadable, malformed, or unsupported-version configuration file SHALL fail with an overwrite-confirmation error by default, and when overwrite confirmation is explicitly enabled SHALL copy the broken file to a `.corrupt.<timestamp>.bak` sibling backup before atomically persisting the new configuration.

#### Scenario: Unconfirmed save refuses to overwrite a corrupt configuration file
- **WHEN** `settings.json` contains malformed JSON and `save_config` is called with default `SaveOptions` (`allow_overwrite_corrupt: false`)
- **THEN** `save_config` returns an overwrite-confirmation-required error and leaves the original broken file untouched

#### Scenario: Confirmed save backs up the corrupt file before atomic replacement
- **WHEN** `settings.json` contains malformed JSON and `save_config` is called with `allow_overwrite_corrupt: true`
- **THEN** the original broken bytes are copied to a `<filename>.corrupt.<timestamp>.bak` backup and `settings.json` is atomically updated with the valid new JSON
