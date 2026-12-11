# Proposal

## Why

Rounds 2 through 8 need deterministic, offline verification against realistic Antigravity CLI `stdin` payloads, `transcript.jsonl` files, terminal width bounds, `--title` plain-text purity, headless TUI rendering, and the `<20ms` p95 piped cold-start latency budget. Building the fixture corpus, replay/snapshot harness, and benchmark gate up front prevents regression drift across every subsequent feature phase.

## What Changes

- Create the versioned canonical Antigravity fixture corpus under `tests/fixtures/`:
  - `payloads/`: `idle.json`, `working.json`, `tool_use.json`, `tool_confirmation_pending.json`, `error.json`, `narrow_terminal_40.json`, `wide_terminal_160.json`, `minimal_omitted_fields.json`, `non_git_vcs_jj.json`, `non_git_vcs_hg.json`, and `quota_buckets_and_cost.json` (including forward-compatible unknown fields).
  - `transcripts/`: `valid_line1.jsonl`, `empty.jsonl`, and `malformed_line1.jsonl`.
- Build the reusable Rust integration test harness under `tests/harness/`:
  - Subprocess binary runner (`run_piped`) feeding fixture bytes to `CARGO_BIN_EXE_agy-statusline` over piped `stdin` and capturing `stdout`, `stderr`, exit code, and wall-clock duration.
  - ANSI stripper + `unicode-width` / `unicode-segmentation` grapheme cell-width checker asserting every rendered line respects `terminal_width`.
  - Plain-text `--title` validator asserting single-line output with zero ANSI CSI/OSC or control escape sequences.
  - Deterministic golden-snapshot assertion helper with `UPDATE_SNAPSHOTS=1` opt-in refresh.
  - Headless Ratatui `TestBackend` helper scaffold for Round 8 TUI frame/mouse testing.
- Add end-to-end smoke tests (`tests/replay_smoke.rs`) exercising all fixtures and harness invariants against the stub binary.
- Add `scripts/bench-cold-start.sh` running warmup + repeated release piped invocations and failing if p95 latency meets or exceeds `20ms`.

## Capabilities

### New Capabilities
- `payload-replay-harness`: Canonical Antigravity payload/transcript fixture corpus, subprocess replay and visual/width/title snapshot harness, headless TUI backend helper, and `<20ms` cold-start benchmark gate.

### Modified Capabilities

## Impact

- Parent round reference: `openspec/changes/round-1-runtime-packaging-harness/`.
- Depends on: `round-1-phase-1-rust-workspace-and-ci`.
- Consumed by every implementation phase in Rounds 2–8 for automated regression and latency verification.
