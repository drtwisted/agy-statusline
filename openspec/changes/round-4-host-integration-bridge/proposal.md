# Proposal

## Why

Users should be able to install, configure, toggle, and uninstall `agy-statusline` for both Antigravity CLI's `statusLine` and `title` hooks without hand-editing `~/.gemini/antigravity-cli/settings.json` or risking corruption of unrelated CLI settings.

## What Changes

- **Round 4 Investigation Scope (Element 4 — Host Integration Bridge):**
  - Design safe read/validate/backup/atomic-write operations for Antigravity CLI's `settings.json` (`~/.gemini/antigravity-cli/settings.json` on Linux/macOS, `%USERPROFILE%\.gemini\antigravity-cli\settings.json` on Windows, plus optional custom config-path env override).
  - Manage the **`statusLine` block (`F7`)**:
    - `type: "command"`, `command` (resolved binary/install command), `enabled` (boolean), `padding` (integer), `stack_with_default` (boolean).
    - Guard against writing boolean `"statusLine": true/false` (which `agy` ignores as a command-less object).
  - Manage the **`title` block (`F7`, `E10`)**:
    - `type: "command"`, `command` (e.g., `agy-statusline --title`), `enabled` (boolean).
    - Independent install/toggle/uninstall from `statusLine` so users can opt into either or both.
  - Preserve all unrelated keys in `settings.json`, preserve symlinks and file permissions on atomic replace, create backups before mutation, and abort cleanly if existing JSON cannot be parsed.
  - Design installation command detection and status reporting (not installed / installed / different command configured / disabled) for both CLI (`install`/`uninstall`/`doctor`) and the TUI's `Host: agy` tab.
- **Handoff Output:** This investigation change will decompose its work into atomic implementation OpenSpec changes named `round-4-phase-<number>-<phase-title>`.

## Capabilities

### New Capabilities
- `host-integration-bridge`: Safe inspection, backup, atomic installation, toggling, and uninstallation of `statusLine` and `title` command blocks in Antigravity CLI's `settings.json`.

### Modified Capabilities

## Impact

- Parent architecture reference: `openspec/changes/agy-statusline-architecture/`.
- Depends on: Round 1 (runtime, packaging/binary path strategy).
- Consumed by: Rounds 7 (CLI Entrypoint `install`/`uninstall`/`doctor`) and 8 (TUI `Host: agy` tab).
- **Open Questions to Investigate:**
  1. How should `command` paths be formatted across platforms (absolute path vs. `$PATH` binary name vs. `~` expansion) so `sh -c` / `cmd /c` reliably resolves the installed binary?
  2. How should the bridge handle a pre-existing user custom `statusLine` or `title` script (detect, warn, backup, restore on uninstall)?
  3. Should backups keep a single `.bak` or timestamped/versioned backups with rotation?
  4. What diagnostic checks should `doctor` run against `agy` settings (e.g., command executable check, boolean misconfiguration detection, circuit-breaker recovery hints)?
