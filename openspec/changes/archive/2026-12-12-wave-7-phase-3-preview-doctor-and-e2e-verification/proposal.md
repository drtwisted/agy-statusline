# Proposal

## Why

Users need an instant offline way to preview configurations against built-in mock scenarios or real JSON payloads and a read-only `doctor` command to diagnose Antigravity CLI host settings, config health, Git availability, and render latency—plus full end-to-end binary verification proving Wave 7 meets the `<20ms` p95 warm cold-start budget.

## What Changes

- Add `src/cli/preview.rs` implementing `preview`:
  - Mutually exclusive input sources: `--scenario <idle|working|tool_confirm|high_context|error>` (default `working`), `--payload <file>`, or `--stdin`.
  - Display overrides: `--width <cols>`, `--title`, `--preset <name>`, and `--plain`.
  - Strictly read-only rendering reusing Wave 2 (`PresetCatalog`), Wave 3 (`ingest_from_bytes`), Wave 5 (`MockScenario`), and Wave 6 (`RenderEngine`).
- Add `src/cli/doctor.rs` implementing strictly read-only `doctor [--json] [--agy-settings <path>]`:
  - Reports 4 structured sections (`Host`, `Config`, `Environment`, `Render Timing`) in human-readable `[OK]`/`[WARN]`/`[ERR]` format or `--json`.
  - Surfaces Wave 4 `HostReport` diagnostics verbatim (including `"statusLine": true` boolean misconfiguration, missing/non-executable binaries, sidecar status, remediation, and 30-failure circuit-breaker recovery hints).
  - Inspects `agy-statusline` config strictly read-only (never auto-migrating or writing on disk), probes `git --version` with timeout and cache directory accessibility, and measures a live `working` render against the `<20ms` / `<300ms` latency budgets.
  - Exits `0` on `Ok`/`Warn` and `1` when any `Error` finding exists.
- Wire `preview` and `doctor` into `src/cli/mod.rs`, add comprehensive end-to-end binary CLI tests in `tests/cli_e2e.rs`, and verify warm-cache cold-start latency via `scripts/bench-cold-start.sh` (`<20ms` p95).

## Capabilities

### New Capabilities
- `cli-preview-doctor-and-e2e-verification`: Offline and payload-driven `preview` subcommand, strictly read-only `doctor` diagnostics (human + `--json`), end-to-end binary CLI verification, and `<20ms` p95 cold-start verification.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-7-cli-entrypoint-and-modes/`.
- Depends on: `wave-7-phase-1-cli-routing-piped-render-and-safeguards`, `wave-7-phase-2-host-and-config-subcommands`.
- Consumed by: Wave 8 (interactive TUI entry wiring) and end users / Antigravity CLI (`agy`).
