# host-hook-lifecycle-and-command-resolution Specification

## Purpose

Provides cross-platform command formatting and shell quoting, leading-token ownership classification, and independent lifecycle operations (`inspect`, `install`, `configure`, `toggle`, `uninstall`, and opt-in displaced-hook restoration) for Antigravity CLI's `statusLine` and `title` hooks.

## Requirements

### Requirement: Cross-platform command formatting and shell quoting
The command formatter SHALL build Antigravity CLI hook commands for `statusLine` and `title` (`--title`) with optional `--config` forwarding using `Auto` (bare `agy-statusline` if resolvable on `PATH`, else shell-quoted absolute executable path), `BareName`, `AbsolutePath`, or `Custom` strategies, and SHALL never emit unexpanded `~` paths.

#### Scenario: Auto strategy selects bare binary name when resolvable on PATH
- **WHEN** `Auto` formatting runs for `title` while `agy-statusline` is found on `PATH`
- **THEN** the formatted command is `agy-statusline --title` (appending `--config <quoted-path>` when a custom config path is provided)

#### Scenario: Auto strategy falls back to shell-quoted absolute path when off PATH
- **WHEN** `Auto` formatting runs while `agy-statusline` is absent from `PATH` and the executable path contains spaces or quotes
- **THEN** the formatter emits a POSIX single-quoted absolute path on Unix/macOS or Windows double-quoted absolute path on Windows with no unexpanded `~`

#### Scenario: Unexpanded tilde or empty custom command is rejected
- **WHEN** a caller supplies `AbsolutePath("~/bin/agy-statusline")` or `Custom("   ")`
- **THEN** formatting returns a typed command-formatting error

### Requirement: Leading-token command parsing and ownership classification
The host bridge SHALL parse the leading executable token of a configured `command` string across POSIX and Windows quoting conventions and SHALL classify the command as `agy-statusline`-owned only when the executable basename matches `agy-statusline` (or `agy-statusline.exe`), never by substring matching.

#### Scenario: Quoted absolute paths and flagged invocations are recognized as owned
- **WHEN** ownership classification inspects `'/Users/My Name/.local/bin/agy-statusline' --title` or `"C:\Tools\agy-statusline.exe" --config "C:\cfg.json"`
- **THEN** classification identifies the command as owned by `agy-statusline`

#### Scenario: Wrapper script mentioning agy-statusline in arguments is classified as external
- **WHEN** ownership classification inspects `node /home/me/agy-statusline-wrapper.js`
- **THEN** classification parses the leading token `node` and reports it as an external command

### Requirement: Independent inspection and structured management of statusLine and title
The host bridge SHALL inspect, install, configure, toggle, and uninstall `statusLine` (`type`, `command`, `enabled`, `padding`, `stack_with_default`) and `title` (`type`, `command`, `enabled`) independently while preserving unrelated settings and never writing boolean hook values.

#### Scenario: Installing and configuring statusLine and title independently
- **WHEN** a caller installs `statusLine` (`padding: 1`, `stack_with_default: true`) and `title`, then toggles only `title` off
- **THEN** `statusLine` remains an enabled structured object with `type: "command"`, `padding: 1`, and `stack_with_default: true`, while `title` remains a structured object with `type: "command"` and `enabled: false`

#### Scenario: Toggling preserves configured statusLine options
- **WHEN** an installed `statusLine` hook with `padding: 2` and `stack_with_default: true` is disabled and re-enabled via toggle
- **THEN** `padding` remains `2`, `stack_with_default` remains `true`, and `statusLine` is never written as a boolean

### Requirement: External hook conflict guard and command-less shape auto-repair
Installing a hook SHALL auto-repair command-less invalid shapes (such as boolean `"statusLine": true/false`) after backup without requiring force, while refusing to overwrite an `ExternalCommand` or command-bearing malformed object unless `force` is explicitly enabled.

#### Scenario: Boolean misconfiguration is auto-repaired without force
- **WHEN** `settings.json` contains `"statusLine": true` and `install` runs with `force: false`
- **THEN** the bridge backs up `settings.json` and replaces `statusLine` with a valid structured command object

#### Scenario: External command or command-bearing invalid object requires force
- **WHEN** `settings.json` contains an external `statusLine` command (or a malformed object with a non-empty `command` string) and `install` runs with `force: false`
- **THEN** `install` returns a conflict error and leaves `settings.json` unchanged on disk

### Requirement: Displaced-hook snapshotting and opt-in restore on uninstall
When forced installation replaces an external or command-bearing hook, the bridge SHALL snapshot its raw JSON block into the sidecar store without adding foreign keys to `settings.json`; uninstallation SHALL refuse removing external hooks without force, cleanly delete owned hooks by default, and restore the saved block while clearing its sidecar slot when opt-in restore is requested.

#### Scenario: Forced install snapshots external hook and opt-in restore puts it back
- **WHEN** `install` with `force: true` replaces an external `statusLine` block and `uninstall` later runs with `restore_previous: true`
- **THEN** `settings.json` contains no foreign metadata keys while installed, and after opt-in restore `statusLine` equals the exact displaced raw JSON block while its sidecar slot is cleared

#### Scenario: Default uninstall removes owned hook cleanly and protects external hooks
- **WHEN** `uninstall` runs with `restore_previous: false` on an owned `title` hook versus an external `statusLine` hook (with `force: false`)
- **THEN** the owned `title` key is removed cleanly while the external `statusLine` call returns a conflict error leaving `settings.json` unchanged

#### Scenario: Opt-in restore fails cleanly when no displaced snapshot exists
- **WHEN** `uninstall` runs with `restore_previous: true` for a hook that has no snapshot in the sidecar store
- **THEN** `uninstall` returns a typed no-displaced-hook error and leaves `settings.json` untouched
