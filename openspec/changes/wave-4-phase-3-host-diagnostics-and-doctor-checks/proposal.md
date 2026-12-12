# Proposal

## Why

Both `agy-statusline doctor` (Wave 7) and the TUI's `Host: agy` tab (Wave 8) need one authoritative, read-only diagnostic report explaining why a host hook is healthy, misconfigured, or broken—including boolean hook traps, missing/non-executable binaries, invalid `statusLine` options, and how to recover from Antigravity CLI's 30-failure circuit breaker.

## What Changes

- Implement `src/host/doctor.rs`:
  - Structured `HostReport` and `HostDiagnostic` types (`Severity::{Ok, Warn, Error}`, stable diagnostic `code`, optional `HookKind`, human-readable `message`, actionable `remediation` hint).
  - Read-only diagnostic checks covering:
    1. Settings file existence, symlink target resolution, readability/writability, permissions, and valid JSON object root.
    2. Hook shape validation (explicitly detecting boolean `"statusLine": true/false` and `"title": true/false`, invalid `type`, and missing/empty `command`).
    3. Hook ownership, enabled/disabled state, and availability of a displaced-hook restore snapshot in the sidecar store.
    4. Command executability verification (parsing leading executable token and resolving against injectable `PATH` or filesystem, checking Unix executable bits on Unix).
    5. `statusLine` option sanity (`padding` non-negative integer, `stack_with_default` boolean) and 30-consecutive-failure circuit-breaker recovery hints whenever a hook is misconfigured or non-executable.
- Finalize the public `src/host/mod.rs` facade and re-exports cleanly for Wave 7 and Wave 8 consumers.
- Add end-to-end integration tests under `tests/` exercising full inspect → install → toggle → diagnose → force-replace → uninstall/restore-previous workflows across symlinked and permission-restricted `settings.json` fixtures.

## Capabilities

### New Capabilities
- `host-diagnostics-and-doctor-checks`: Structured read-only Antigravity host diagnostic reporting covering settings health, boolean/shape misconfigurations, command executability, `statusLine` field sanity, and circuit-breaker recovery hints.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-4-host-integration-bridge/`.
- Depends on: `wave-4-phase-1-settings-path-and-atomic-io` and `wave-4-phase-2-hook-lifecycle-and-command-resolution`.
- Consumed by: Wave 7 (CLI `doctor`, `install`, `uninstall`) and Wave 8 (TUI `Host: agy` tab).
