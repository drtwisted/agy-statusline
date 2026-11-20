# Proposal

## Why

`agy-statusline` must satisfy two demanding constraints in a single unified binary: ultra-low cold-start latency during piped renders (Antigravity CLI invokes the command via `sh -c` on state changes, throttled to 300ms with a 5s timeout) and a rich, mouse-enabled split-pane workbench TUI. Resolving the runtime/language stack, packaging strategy, and payload-replay test harness first unlocks concrete design decisions for Rounds 2 through 8.

## What Changes

- **Round 1 Investigation Scope (Element 1 — Runtime, Packaging & Test Harness):**
  - Evaluate and select the implementation stack for the unified executable (comparing e.g. Go + Bubble Tea/Lip Gloss, Rust + Ratatui, TypeScript/Bun compiled binary, or alternatives) against cold-start latency, mouse-first split-pane TUI ergonomics, single-binary distribution, and cross-platform support (Linux/macOS/Windows).
  - Define the build, packaging, release, and installation channels (e.g., standalone binary, Homebrew, npm/bun wrapper, `go install` / `cargo install`).
  - Design the **Payload Replay & Visual Snapshot Test Harness** so Rounds 2–8 can test piped `statusLine` output, `--title` output, width truncation, and TUI state transitions without requiring live `agy` sessions.
  - Establish repository layout, coding conventions, lint/test/build scripts, and cold-start performance benchmarks.
- **Handoff Output:** This investigation change will decompose its work into atomic implementation OpenSpec changes named `round-1-phase-<number>-<phase-title>`.

## Capabilities

### New Capabilities
- `runtime-packaging-harness`: Technology stack selection, repository/build/packaging standards, cold-start latency targets, and automated payload-replay/snapshot testing harness for `agy-statusline`.

### Modified Capabilities

## Impact

- Parent architecture reference: `openspec/changes/agy-statusline-architecture/`.
- Unblocks concrete library, schema, and testing choices for Rounds 2–8.
- **Open Questions to Investigate:**
  1. Which language + TUI framework best balances `<20ms` piped cold-start with mouse-driven multi-column gallery + split-pane inspector rendering?
  2. Should piped render mode lazily avoid initializing TUI dependencies for minimum startup overhead?
  3. What canonical Antigravity JSON fixture corpus (`idle`, `working`, `tool_use`, `tool_confirmation_pending`, `error`, narrow terminal, missing optional fields) should live in the test harness?
  4. How should cross-platform binary packaging and version updates work?
