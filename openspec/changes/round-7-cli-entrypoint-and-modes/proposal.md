# Proposal

## Why

As a unified executable, `agy-statusline` must reliably detect whether it is being invoked by Antigravity CLI in piped render mode, launched interactively by a user to open the TUI workbench, or run via non-interactive utility subcommands—while strictly preventing non-zero exits that would trip Antigravity CLI's 30-failure circuit breaker.

## What Changes

- **Round 7 Investigation Scope (Element 7 — CLI Entrypoint & Execution Modes):**
  - Design **Mode Routing**:
    - Piped `stdin` (non-TTY) -> fast **Status Line Render Mode** (default) or **Window Title Render Mode** (`--title`).
    - Interactive TTY (no subcommand) -> launches the Round 8 **Interactive Workbench TUI** (with clean placeholder/wiring hook until Round 8 completes).
  - Design **CLI Flags & Non-Interactive Subcommands (`F9`)**:
    - `--config <path>` (custom settings file override)
    - `--title` (render single-line plain-text window title from `stdin`)
    - `--version` / `--help`
    - `install` / `uninstall` (non-interactive host integration for `statusLine` and/or `--title`, delegating to Round 4)
    - `preview` (render current config against built-in mock payloads or a supplied JSON file, with optional `--width` and `--title`)
    - `doctor` (verify `agy` settings, config health, Git availability, cold-start timing)
  - Design the **Zero-Crash Piped Safeguard**:
    - In piped render modes, catch malformed `stdin`, invalid config (`F8`), collector errors, and internal panics gracefully—always emitting safe fallback output and exiting `0` so `agy`'s 30-consecutive-failure circuit breaker never disables the status line.
    - Enforce a strict internal execution deadline safely below Antigravity CLI's 5-second timeout.
- **Handoff Output:** This investigation change will decompose its work into atomic implementation OpenSpec changes named `round-7-phase-<number>-<phase-title>`.

## Capabilities

### New Capabilities
- `cli-entrypoint-and-modes`: Unified CLI argument parsing, TTY vs. piped mode detection, non-interactive utility subcommands, execution deadline enforcement, and circuit-breaker-safe error handling.

### Modified Capabilities

## Impact

- Parent architecture reference: `openspec/changes/agy-statusline-architecture/`.
- Depends on: Rounds 1–6 (completing Round 7 delivers a fully working end-to-end piped `statusLine` + `--title` tool).
- Consumed by: Round 8 (interactive TUI entry wiring) and end users / Antigravity CLI.
- **Open Questions to Investigate:**
  1. What exact TTY detection rules handle edge cases across Linux, macOS, Windows, and CI/test harnesses (e.g., `preview --stdin` vs. implicit piped detection)?
  2. What internal timeout budget (e.g., 1.5s–2s hard cap) guarantees we always flush partial/cached output well before `agy`'s 5s kill switch?
  3. Should `export` and `import` also be exposed as CLI subcommands alongside the TUI dialog (`F6`)?
  4. What diagnostic output should `doctor` produce when `agy` settings have `"statusLine": true` or a broken command path?
