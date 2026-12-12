# host-integration-bridge Specification

## Purpose

Provides safe, cross-platform inspection, rotating backup, symlink- and permission-preserving atomic persistence, lifecycle management, opt-in displaced-hook restoration, and diagnostic health checks for Antigravity CLI's `statusLine` and `title` hooks in `settings.json`.

## Requirements

### Requirement: Cross-platform Antigravity settings path resolution
The host bridge SHALL resolve Antigravity CLI's `settings.json` path with precedence: explicit caller override, then `AGY_SETTINGS_PATH`, then `~/.gemini/antigravity-cli/settings.json` on Unix/macOS or `%USERPROFILE%\.gemini\antigravity-cli\settings.json` on Windows, rejecting blank explicit overrides.

#### Scenario: Explicit override takes precedence over environment variables
- **WHEN** a caller supplies an explicit settings path alongside a non-empty `AGY_SETTINGS_PATH`
- **THEN** the resolver returns the explicit path without consulting `AGY_SETTINGS_PATH` or platform defaults

#### Scenario: Environment override and platform fallbacks
- **WHEN** no explicit override is provided and `AGY_SETTINGS_PATH` is unset or whitespace-only
- **THEN** the resolver returns `$HOME/.gemini/antigravity-cli/settings.json` on Unix/macOS or `%USERPROFILE%\.gemini\antigravity-cli\settings.json` on Windows

#### Scenario: Blank explicit override is rejected
- **WHEN** a caller provides an empty or whitespace-only explicit settings path
- **THEN** the resolver returns a typed path-resolution error

### Requirement: Symlink-preserving and permission-preserving atomic persistence
Before mutating an existing Antigravity `settings.json`, the host bridge SHALL resolve symlink chains (bounded against cycles), require a valid JSON object root, preserve all unrelated keys verbatim, preserve existing file permissions, and replace the resolved target atomically via a synced sibling temp file.

#### Scenario: Updating settings through a symlink preserves symlink, permissions, and unrelated keys
- **WHEN** `settings.json` is a symlink to a mode `0600` target containing unrelated Antigravity keys and a hook mutation runs
- **THEN** the target file is atomically replaced with preserved mode `0600` and all unrelated keys intact, and `settings.json` remains a symlink to that target

#### Scenario: Malformed JSON aborts mutation without touching disk
- **WHEN** `settings.json` contains invalid JSON or a non-object JSON root and a write operation runs
- **THEN** the bridge returns a parse or invalid-root error and leaves the file bytes on disk unmodified

### Requirement: Timestamped rotating backups before mutation
Before modifying an existing Antigravity `settings.json`, the host bridge SHALL copy its original bytes to a sibling timestamped backup (`settings.json.agy-statusline.<unix_ts>.bak`) preserving permissions and prune only older `agy-statusline`-created backups beyond the latest 5.

#### Scenario: Backup rotation retains latest five bridge backups and leaves user backups untouched
- **WHEN** a seventh mutation runs against an existing `settings.json` in a directory that also contains a user-created `settings.json.bak`
- **THEN** the bridge writes the new timestamped backup, retains only the 5 newest `settings.json.agy-statusline.*.bak` files, and leaves `settings.json.bak` untouched

### Requirement: Structured statusLine and title hook management
The host bridge SHALL independently inspect, install, configure, toggle, and uninstall the `statusLine` (`type`, `command`, `enabled`, `padding`, `stack_with_default`) and `title` (`type`, `command`, `enabled`) object blocks, and SHALL never write boolean values for either block.

#### Scenario: Independent installation and toggling of statusLine and title hooks
- **WHEN** a caller installs `statusLine` and `title`, then disables only `title`
- **THEN** `statusLine` remains an enabled command object with its configured `padding` and `stack_with_default`, while `title` remains a structured command object with `"enabled": false`

#### Scenario: Uninstalling a single hook preserves the sibling hook
- **WHEN** both `statusLine` and `title` are installed by `agy-statusline` and the caller uninstalls only `statusLine`
- **THEN** the `statusLine` key is removed from `settings.json` while `title` and all unrelated settings remain intact

### Requirement: Cross-platform command formatting and ownership classification
The host bridge SHALL format commands using bare `agy-statusline` when resolvable on `PATH` or a shell-quoted absolute executable path otherwise (never unexpanded `~`), with explicit strategy overrides and optional `--config` forwarding, and SHALL classify ownership by parsing the leading executable token basename.

#### Scenario: Auto command strategy selects bare name when on PATH and quoted absolute path otherwise
- **WHEN** command resolution runs in `Auto` mode with `agy-statusline` present on `PATH` versus absent from `PATH` with spaces in the executable path
- **THEN** it emits `agy-statusline` (or `agy-statusline --title`) when on `PATH`, and a properly shell-quoted absolute path without unexpanded `~` when off `PATH`

#### Scenario: Wrapper command mentioning agy-statusline in arguments is classified as external
- **WHEN** `settings.json` configures `"command": "node /home/me/agy-statusline-wrapper.js"`
- **THEN** ownership classification parses the leading token `node` and reports `ExternalCommand` rather than `Installed`

### Requirement: External hook conflict guard and sidecar opt-in restore
When an existing hook belongs to an external command or malformed command-bearing object, the host bridge SHALL refuse overwrite or removal without explicit force confirmation; on forced install it SHALL snapshot the displaced raw JSON block in a sidecar file outside `agy`'s `settings.json` for opt-in restore on uninstall.

#### Scenario: Installing over an external command requires force and snapshots the displaced block
- **WHEN** `statusLine` is configured with an external script and `install` runs first with `force: false` and then with `force: true`
- **THEN** the unforced call fails with an external-command conflict error leaving disk unchanged, and the forced call backs up `settings.json`, saves the displaced raw `statusLine` JSON in the sidecar file, and installs `agy-statusline` without adding foreign keys to `settings.json`

#### Scenario: Auto-repairing boolean misconfiguration without force
- **WHEN** `settings.json` contains `"statusLine": true` (boolean with no user command) and `install` runs with `force: false`
- **THEN** the bridge backs up `settings.json` and replaces `"statusLine"` with a valid structured command object without requiring `force`

#### Scenario: Clean uninstall versus opt-in restore-previous
- **WHEN** `agy-statusline` was force-installed over an external `statusLine` command and `uninstall` runs with `restore_previous: false` versus `restore_previous: true`
- **THEN** `restore_previous: false` removes the `statusLine` key cleanly, whereas `restore_previous: true` restores the exact displaced raw JSON block into `settings.json` and clears that hook's sidecar entry

### Requirement: Structured host diagnostics and doctor health checks
The host bridge SHALL produce a structured diagnostic report covering settings JSON/symlink/permission health, boolean or malformed hook shapes, hook ownership and enabled status, command executability on `PATH` or disk, `statusLine` field sanity, and 30-failure circuit-breaker recovery hints.

#### Scenario: Detecting boolean statusLine and non-executable command
- **WHEN** host diagnostics inspect a `settings.json` with `"statusLine": true` and a `title` block pointing to a non-existent binary
- **THEN** the report emits structured errors identifying the boolean misconfiguration and missing executable alongside actionable remediation and circuit-breaker recovery hints

### Requirement: Atomic phase decomposition for Wave 4
Wave 4 (`wave-4-host-integration-bridge`) SHALL decompose its implementation into three atomic Phase Implementation OpenSpec changes (`wave-4-phase-1-settings-path-and-atomic-io`, `wave-4-phase-2-hook-lifecycle-and-command-resolution`, and `wave-4-phase-3-host-diagnostics-and-doctor-checks`) executed sequentially.

#### Scenario: Tracking Wave 4 execution through three sequential phase handoffs
- **WHEN** Wave 4 planning completes
- **THEN** all three proposal-only `wave-4-phase-*` handoff changes exist under `openspec/changes/` and are tracked in `wave-4-host-integration-bridge/tasks.md`
