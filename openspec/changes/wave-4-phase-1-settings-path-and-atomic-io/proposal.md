# Proposal

## Why

Safe host integration requires rock-solid low-level file primitives before any hook mutation logic runs: resolving Antigravity CLI's `settings.json` path across platforms, preserving symlinks and file permissions during atomic writes, maintaining bounded timestamped backups, rejecting malformed JSON without touching disk, and persisting displaced-hook snapshots outside `agy`'s `settings.json`.

## What Changes

- Implement `src/host/paths.rs`:
  - Cross-platform `settings.json` path resolver with strict precedence: explicit caller override (rejecting blank/whitespace-only paths), `AGY_SETTINGS_PATH`, then `$HOME/.gemini/antigravity-cli/settings.json` (Unix/macOS) or `%USERPROFILE%\.gemini\antigravity-cli\settings.json` (Windows), with injectable environment/platform lookups for deterministic tests.
  - Helper deriving the displaced-hook sidecar path (`host-displaced-hooks.json`) inside `agy-statusline`'s configuration directory.
- Implement `src/host/io.rs`:
  - Bounded symlink-chain resolution (`MAX_SYMLINK_DEPTH = 40`, relative & dangling symlinks supported, cycle rejection).
  - Strict JSON object root load/parse (`serde_json::Map<String, Value>`) that preserves unrelated keys verbatim and aborts cleanly on invalid JSON or non-object roots.
  - Sibling timestamped backup writer (`settings.json.agy-statusline.<unix_ts>.bak` with deterministic collision suffixing) that preserves source file permissions and rotates to keep the latest 5 `agy-statusline`-created backups without touching user-created `.bak` files.
  - Permission-preserving atomic file replacement (write to unique sibling temp file, apply existing target `fs::Permissions`, `sync_all`, atomic `rename`).
- Implement `src/host/sidecar.rs`:
  - Atomic read/write/clear store for displaced hook raw JSON blocks (`statusLine` and `title` tracked independently with displacement timestamp) in `host-displaced-hooks.json`.
- Wire module declarations in `src/host/mod.rs` and add comprehensive unit tests covering path precedence, symlink & permission preservation, malformed JSON non-mutation, backup rotation, and sidecar round-trips.

## Capabilities

### New Capabilities
- `host-settings-path-and-atomic-io`: Cross-platform Antigravity `settings.json` path resolution, symlink- and permission-preserving atomic JSON persistence, rotating timestamped backups, and displaced-hook sidecar storage.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-4-host-integration-bridge/`.
- Depends on: Wave 1 (Rust workspace & CI) and Wave 2 (`src/config/paths.rs` conventions).
- Consumed by: `wave-4-phase-2-hook-lifecycle-and-command-resolution` and `wave-4-phase-3-host-diagnostics-and-doctor-checks`.
