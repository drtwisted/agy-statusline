# Proposal

## Why

Once safe atomic I/O and backup/sidecar primitives exist, `agy-statusline` needs deterministic cross-platform command formatting, accurate ownership classification, and safe independent lifecycle operations for both `statusLine` and `title` blocks so users can install, configure, toggle, uninstall, or restore displaced custom hooks without risking schema corruption or silent overwrites.

## What Changes

- Implement `src/host/command.rs`:
  - `CommandStrategy` (`Auto`, `BareName`, `AbsolutePath(PathBuf)`, `Custom(String)`) formatting commands for `statusLine` and `title` (`--title`), with optional `--config <path>` forwarding and injectable `PATH` / executable lookups.
  - Cross-platform shell quoting for `sh -c` (POSIX single-quote escaping) and `cmd /c` (Windows double-quote escaping), never emitting unexpanded `~`.
  - Leading executable token parser and ownership classifier checking executable basename (`agy-statusline` / `agy-statusline.exe`) rather than substring matching.
- Implement `src/host/hooks.rs`:
  - Typed models for `HookKind` (`StatusLine`, `Title`), `HookState` (`NotInstalled`, `Installed`, `InstalledDisabled`, `ExternalCommand`, `InvalidShape`), `StatusLineOptions` (`padding`, `stack_with_default`, `enabled`), and `TitleOptions` (`enabled`).
  - Independent `inspect`, `install`, `configure`, `toggle`, and `uninstall` operations managing structured command objects (`type: "command"`) and never writing boolean values.
  - Conflict guard: auto-repair command-less invalid shapes (such as `"statusLine": true/false`) after backup without `--force`, while refusing `ExternalCommand` or command-bearing malformed objects unless `force: true`.
  - Displaced-hook snapshot & opt-in restore: on forced install over an `ExternalCommand`, snapshot the displaced raw JSON block into `sidecar.rs`; on `uninstall`, cleanly remove `agy-statusline`'s block by default, refuse removing `ExternalCommand` unless `force: true`, and support `restore_previous: true` to restore the displaced raw block and clear its sidecar entry.
- Wire exports in `src/host/mod.rs` and add unit tests covering command quoting/parsing, ownership edge cases, boolean auto-repair, external-command guards, independent hook toggling, and sidecar restore flows.

## Capabilities

### New Capabilities
- `host-hook-lifecycle-and-command-resolution`: Cross-platform command formatting, leading-token ownership classification, and independent `statusLine` and `title` hook inspection, installation, toggling, uninstallation, and opt-in displaced-hook restoration.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-4-host-integration-bridge/`.
- Depends on: `wave-4-phase-1-settings-path-and-atomic-io`.
- Consumed by: `wave-4-phase-3-host-diagnostics-and-doctor-checks`, Wave 7 (CLI `install`/`uninstall`), and Wave 8 (TUI `Host: agy` tab).
