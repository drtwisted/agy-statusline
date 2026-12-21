# Spec Delta

## ADDED Requirements

### Requirement: Stale or mismatched installed hook binary diagnostics
For every installed `agy-statusline`-owned hook whose leading command token resolves to an executable file while `CommandEnv::current_exe` is available, `diagnose_host` SHALL compare canonicalized executable paths (and file metadata when distinct) without spawning subprocesses and SHALL emit a `Warn` diagnostic (`hook.command_stale`) with actionable refresh guidance whenever they differ.

#### Scenario: Installed owned hook points to a different binary than current_exe
- **WHEN** `diagnose_host` inspects an owned `statusLine` hook resolving to `/usr/local/bin/agy-statusline` while `CommandEnv::current_exe` resolves to a different canonical binary path on disk
- **THEN** `diagnose_host` emits a `Warn` diagnostic with code `hook.command_stale` naming both paths (plus relative age/size context when available) and remediation to refresh the hook, while executing zero subprocesses

#### Scenario: Installed hook resolving to the same canonical executable or external hook emits no stale warning
- **WHEN** `diagnose_host` inspects an owned hook whose resolved executable canonicalizes to the same path as `current_exe`, an owned hook when `current_exe` is `None`, or an external non-`agy-statusline` hook
- **THEN** `diagnose_host` emits zero `hook.command_stale` warnings
