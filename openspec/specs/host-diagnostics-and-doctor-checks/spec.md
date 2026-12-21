# host-diagnostics-and-doctor-checks Specification

## Purpose

Provides read-only, structured Antigravity CLI host diagnostic checks (`HostReport` and `HostDiagnostic`) covering settings file health, boolean/malformed hook detection, ownership and sidecar status, command executability verification, `statusLine` field sanity, and 30-failure circuit-breaker recovery hints, together with the finalized `src/host` public facade and end-to-end integration tests.

## Requirements

### Requirement: Read-only settings file, symlink, permission, and JSON health diagnostics
The host doctor SHALL inspect Antigravity CLI's `settings.json` strictly read-only without mutating disk, reporting symlink resolution failures, missing settings files, read-only or unreadable targets, invalid JSON syntax, and non-object JSON roots as structured diagnostics with actionable remediation.

#### Scenario: Malformed JSON and symlink cycle emit structured errors without touching disk
- **WHEN** `diagnose_host` inspects a `settings.json` containing truncated JSON or a symlink cycle
- **THEN** it returns a `HostReport` with `Error`-severity diagnostics identifying the failure and remediation while leaving disk unchanged

#### Scenario: Missing settings file reports non-fatal guidance without creating files
- **WHEN** `diagnose_host` inspects a `settings.json` path that does not yet exist
- **THEN** it reports that no settings file exists yet, leaves `settings_exists` as `false`, and creates no files on disk

### Requirement: Hook shape, boolean misconfiguration, and statusLine field diagnostics
The host doctor SHALL validate both `statusLine` and `title` entries, explicitly flagging boolean values (`true`/`false`), wrong or missing `type`, missing or empty `command`, and invalid `statusLine` fields (`padding` negative/non-integer or `stack_with_default` non-boolean) with remediation notes.

#### Scenario: Boolean statusLine misconfiguration emits dedicated error and remediation
- **WHEN** `settings.json` contains `"statusLine": true`
- **THEN** `diagnose_host` emits an `Error` diagnostic specifically noting that Antigravity CLI ignores boolean `statusLine` values and recommending `install` to write a structured command object

#### Scenario: Invalid statusLine padding or stack_with_default field emits error
- **WHEN** `settings.json` sets `"statusLine": { "type": "command", "command": "agy-statusline", "padding": -1, "stack_with_default": "yes" }`
- **THEN** `diagnose_host` reports `Error` diagnostics identifying the invalid `padding` and `stack_with_default` fields

### Requirement: Hook ownership, enabled state, and sidecar availability diagnostics
The host doctor SHALL report whether each hook is owned and enabled, owned and disabled, configured with an external command, or not installed, and SHALL surface whether a displaced-hook snapshot is available for opt-in restore (or warn if the sidecar file is malformed).

#### Scenario: Reporting healthy owned hook alongside disabled sibling and available restore snapshot
- **WHEN** `statusLine` is installed and enabled with a displaced snapshot in the sidecar and `title` is installed but disabled
- **THEN** `HostReport` reflects both hook states, emits an `Ok` diagnostic for the healthy hook, a `Warn` diagnostic for the disabled hook, and a diagnostic noting that a displaced `statusLine` snapshot can be restored

#### Scenario: Malformed sidecar file emits warning without blocking settings diagnostics
- **WHEN** `host-displaced-hooks.json` contains invalid JSON while `settings.json` is valid
- **THEN** `diagnose_host` still evaluates `settings.json` hooks and emits a `Warn` diagnostic describing the unreadable sidecar file

### Requirement: Command executability verification and circuit-breaker recovery hints
For every configured hook command, the host doctor SHALL parse the leading executable token, verify it resolves to an existing executable file via absolute/relative path or injectable `PATH`, and SHALL include Antigravity CLI's 30-consecutive-failure circuit-breaker recovery guidance whenever a hook is misconfigured or non-executable.

#### Scenario: Missing or non-executable binary triggers error with circuit-breaker recovery hint
- **WHEN** a hook configures `"command": "/nonexistent/path/agy-statusline --title"` or a file lacking Unix execute permission
- **THEN** `diagnose_host` emits an `Error` diagnostic identifying the unresolvable/non-executable binary and includes recovery guidance mentioning the 30-failure session circuit breaker and restarting `agy`

#### Scenario: Resolvable executable on PATH passes executability check
- **WHEN** `statusLine` configures `"command": "agy-statusline"` and an executable `agy-statusline` exists on the injected `PATH`
- **THEN** `diagnose_host` reports an `Ok` executability check with zero errors

### Requirement: End-to-end host bridge facade and workflow integration coverage
The `src/host/mod.rs` facade SHALL re-export all public path, I/O, sidecar, command, hook lifecycle, and diagnostic types cleanly, and integration tests under `tests/` SHALL verify full inspect, install, configure, toggle, diagnose, force-replace, backup rotation, and uninstall/restore-previous workflows across symlinked and permission-restricted `settings.json` fixtures.

#### Scenario: Full lifecycle and doctor round-trip through symlinked mode-0600 settings
- **WHEN** an integration test runs inspect, force-install over an external hook, configure, toggle, diagnose, rotating writes, and opt-in restore-previous through a symlinked mode-`0600` `settings.json`
- **THEN** the symlink, `0600` permissions, unrelated keys, rotating backups (max 5), doctor diagnostics, and restored original hook block all pass verification

### Requirement: Stale or mismatched installed hook binary diagnostics
For every installed `agy-statusline`-owned hook whose leading command token resolves to an executable file while `CommandEnv::current_exe` is available, `diagnose_host` SHALL compare canonicalized executable paths (and file metadata when distinct) without spawning subprocesses and SHALL emit a `Warn` diagnostic (`hook.command_stale`) with actionable refresh guidance whenever they differ.

#### Scenario: Installed owned hook points to a different binary than current_exe
- **WHEN** `diagnose_host` inspects an owned `statusLine` hook resolving to `/usr/local/bin/agy-statusline` while `CommandEnv::current_exe` resolves to a different canonical binary path on disk
- **THEN** `diagnose_host` emits a `Warn` diagnostic with code `hook.command_stale` naming both paths (plus relative age/size context when available) and remediation to refresh the hook, while executing zero subprocesses

#### Scenario: Installed hook resolving to the same canonical executable or external hook emits no stale warning
- **WHEN** `diagnose_host` inspects an owned hook whose resolved executable canonicalizes to the same path as `current_exe`, an owned hook when `current_exe` is `None`, or an external non-`agy-statusline` hook
- **THEN** `diagnose_host` emits zero `hook.command_stale` warnings
