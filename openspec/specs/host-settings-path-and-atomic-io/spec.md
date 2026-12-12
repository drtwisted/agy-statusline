# host-settings-path-and-atomic-io Specification

## Purpose

Provides cross-platform Antigravity CLI `settings.json` and sidecar path resolution, bounded symlink resolution, strict JSON object reading, permission-preserving atomic persistence, timestamped rotating backups, and atomic displaced-hook sidecar storage for `src/host/`.

## Requirements

### Requirement: Cross-platform Antigravity settings and sidecar path resolution
The host path resolver SHALL determine Antigravity CLI's `settings.json` path in precedence order—explicit caller override, then `AGY_SETTINGS_PATH`, then `$HOME/.gemini/antigravity-cli/settings.json` on Unix/macOS or `%USERPROFILE%\.gemini\antigravity-cli\settings.json` on Windows—rejecting blank explicit overrides, and SHALL derive the displaced-hook sidecar path as `<config_dir>/host-displaced-hooks.json`.

#### Scenario: Explicit override supersedes environment and platform defaults
- **WHEN** a caller provides an explicit non-blank settings path while `AGY_SETTINGS_PATH` and `HOME` are also set
- **THEN** the resolver returns the explicit path verbatim

#### Scenario: Blank explicit override returns a typed error
- **WHEN** a caller provides an empty or whitespace-only explicit settings path
- **THEN** the resolver returns a typed blank-override error

#### Scenario: Environment override and platform fallbacks
- **WHEN** no explicit override is supplied and `AGY_SETTINGS_PATH` is unset or whitespace-only
- **THEN** the resolver returns `$HOME/.gemini/antigravity-cli/settings.json` on Unix/macOS or `%USERPROFILE%\.gemini\antigravity-cli\settings.json` on Windows, and returns a missing-home error if the required platform variable is unset

#### Scenario: Deriving displaced-hook sidecar path
- **WHEN** a caller supplies `agy-statusline`'s configuration directory
- **THEN** the sidecar path helper returns `<config_dir>/host-displaced-hooks.json`

### Requirement: Bounded symlink-chain resolution for host files
The host I/O layer SHALL resolve symlink chains (including relative and dangling symlinks) up to 40 hops before reading, backing up, or replacing a target file, and SHALL abort with a symlink-cycle error when resolution exceeds the hop limit.

#### Scenario: Relative and dangling symlink targets resolve cleanly
- **WHEN** `settings.json` is a relative symlink pointing to an existing or not-yet-existing target file
- **THEN** resolution returns the real destination path and atomic writes update or create that destination while keeping `settings.json` as a symlink

#### Scenario: Symlink cycle aborts safely
- **WHEN** two symlinks point to each other forming a cycle
- **THEN** resolution fails with a typed symlink-cycle error without modifying disk

### Requirement: Strict JSON object loading and verbatim unrelated-key preservation
Reading an existing `settings.json` SHALL parse its bytes strictly as a JSON object root, SHALL treat a missing file (or dangling symlink) as absent without writing to disk, and SHALL return a typed parse or non-object-root error without mutating disk when the file is malformed.

#### Scenario: Missing settings file reports absent cleanly
- **WHEN** the resolved `settings.json` path does not exist on disk
- **THEN** loading returns an empty object state marked as not-yet-existing and creates no files

#### Scenario: Invalid JSON or non-object root aborts without mutation
- **WHEN** `settings.json` contains truncated JSON or a top-level JSON array (`[]`)
- **THEN** loading returns a parse or invalid-root error and leaves the original file bytes untouched

#### Scenario: Unrelated keys survive round-trip writes verbatim
- **WHEN** `settings.json` contains unrelated nested objects, arrays, numbers, and booleans and one hook key is updated
- **THEN** all unrelated keys and values remain present and structurally identical after persistence

### Requirement: Permission-preserving atomic persistence with rotating timestamped backups
Writing an updated `settings.json` SHALL copy existing file bytes to a sibling timestamped backup (`<filename>.agy-statusline.<unix_ts>.bak`, with collision suffixing if needed) preserving source permissions, prune only older `agy-statusline`-created backups beyond the latest 5, and atomically replace the resolved target via a synced sibling temp file that preserves existing file permissions.

#### Scenario: Atomic write preserves symlink and restrictive permissions
- **WHEN** an existing mode `0600` target referenced through a symlink is updated via atomic write
- **THEN** the target and its sibling backup both retain mode `0600`, the symlink remains intact, and no leftover temp files remain

#### Scenario: Backup rotation retains only the latest five bridge backups
- **WHEN** seven consecutive updates run against an existing `settings.json` alongside an unrelated user backup `settings.json.bak`
- **THEN** only the five newest `settings.json.agy-statusline.*.bak` files remain on disk and `settings.json.bak` is untouched

#### Scenario: Rapid same-second writes produce distinct backups
- **WHEN** two updates execute within the same Unix second
- **THEN** both backups succeed using deterministic collision suffixes without overwriting each other

### Requirement: Atomic displaced-hook sidecar persistence
The sidecar store SHALL independently persist, load, and clear displaced raw JSON blocks for `statusLine` and `title` (each recording a Unix displacement timestamp and exact raw JSON value) inside `host-displaced-hooks.json` via atomic replacement, treating a missing sidecar file as empty without creating files on read.

#### Scenario: Saving, reading, and clearing displaced hook entries independently
- **WHEN** displaced raw JSON blocks are stored for both `statusLine` and `title` and then only `statusLine` is cleared
- **THEN** reading the sidecar returns `None` for `statusLine` and the exact preserved raw JSON value and timestamp for `title`

#### Scenario: Missing sidecar reads as empty without touching disk
- **WHEN** `host-displaced-hooks.json` does not exist and the sidecar store is loaded
- **THEN** loading returns an empty store and creates no file on disk
