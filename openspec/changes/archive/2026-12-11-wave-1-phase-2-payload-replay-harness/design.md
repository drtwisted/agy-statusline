# Design

## Context

See `proposal.md` for motivation and parent wave context in `openspec/changes/wave-1-runtime-packaging-harness/design.md` (Decision 4).

Phase 1 (`wave-1-phase-1-rust-workspace-and-ci`) established the single-crate Rust workspace (`Edition 2024`, MSRV `1.85.0`), the `src/` module skeleton for Waves 2–8, the release profile with `panic = "unwind"`, a piped-safe CLI stub (`agy-statusline` and `agy-statusline --title`), and cross-platform CI (`fmt`, `clippy`, `test`). All crates needed by the test harness (`serde_json`, `unicode-width`, `unicode-segmentation`, and `ratatui` with `TestBackend`) are already present in `Cargo.toml`.

## Goals / Non-Goals

**Goals:**
- Provide a realistic, versioned offline fixture corpus (`tests/fixtures/payloads/` and `tests/fixtures/transcripts/`) aligned with the Antigravity CLI `stdin` payload and `transcript.jsonl` contracts documented in `agy-statusline-architecture/design.md`.
- Provide a zero-extra-dependency reusable Rust integration test harness (`tests/harness/mod.rs`) that Waves 2–8 can import via `mod harness;`.
- Exercise all fixtures and harness invariants immediately via `tests/replay_smoke.rs` (both live stub replay + synthetic unit/self-tests for ANSI/Unicode width, title purity, golden snapshots, and headless `TestBackend`).
- Deliver a portable, reproducible cold-start latency gate (`scripts/bench-cold-start.sh`) with strict `<20ms` p95 local enforcement and non-flaky CI diagnostic execution.

**Non-Goals:**
- Implementing production JSON ingestion (`src/ingest/`), rendering (`src/render/`), widgets (`src/widgets/`), or TUI views (`src/tui/`) — those belong to Waves 3, 5, 6, and 8.
- Adding new Cargo dependencies (such as `insta`, `strip-ansi-escapes`, or `assert_cmd`) when small, transparent pure-Rust helpers over existing crates satisfy all requirements cleanly and keep compile times minimal.

## Decisions

### Decision 1: Canonical Fixture Corpus Layout & Schema Fidelity
- **Choice:** Store fixtures under `tests/fixtures/payloads/` (11 JSON files) and `tests/fixtures/transcripts/` (3 JSONL files) using the exact filenames defined in Wave 1 Decision 4:
  - `payloads/`: `idle.json`, `working.json`, `tool_use.json`, `tool_confirmation_pending.json`, `error.json`, `narrow_terminal_40.json`, `wide_terminal_160.json`, `minimal_omitted_fields.json`, `non_git_vcs_jj.json`, `non_git_vcs_hg.json`, `quota_buckets_and_cost.json`.
  - `transcripts/`: `valid_line1.jsonl`, `empty.jsonl`, `malformed_line1.jsonl`.
- **Schema grounding:** Every payload uses Antigravity CLI's documented fields (`cwd`, `session_id`, `conversation_id`, `conversation_title`, `transcript_path`, `workspace.{current_dir,project_dir}`, `version`, `product`, `terminal_width`, `model.{id,display_name,effort}`, `context_window.{total_input_tokens,total_output_tokens,context_window_size,used_percentage,remaining_percentage,current_usage}`, `exceeds_200k_tokens`, `agent_state`, `agent`, `subagents`, `artifact_count`, `task_count`, `pending_input_count`, `tool_confirmation_pending`, `cycle_mode`, `sandbox`, `vim`, `email`, `plan_tier`, `quota`, `cost.{total_usd,subagent_usd,estimated}`, `vcs.type`). Forward-compatible unknown top-level and nested fields (e.g., `future_flag`, `model.future_capability`, `vcs.future_revision_id`) are included in `non_git_vcs_jj.json`, `non_git_vcs_hg.json`, and `quota_buckets_and_cost.json`. `valid_line1.jsonl` starts with a JSON object containing `"step_index": 0` and an ISO-8601 `"created_at"` timestamp.
- **Rationale:** Matches Wave 1 specs 1:1 and gives Waves 2–8 deterministic offline data without coupling to live `agy` sessions.
- **Alternative Considered:** Generating fixtures programmatically in Rust builders only. Rejected because committed JSON/JSONL files can also be piped directly into the binary by `scripts/bench-cold-start.sh` and manual CLI debugging.

### Decision 2: Shared Integration Harness in `tests/harness/mod.rs`
- **Choice:** Place all reusable helpers inside `tests/harness/mod.rs` (Cargo treats `tests/<dir>/mod.rs` as a shared library module rather than a standalone test binary, so any `tests/*.rs` file can declare `mod harness;` with `#![allow(dead_code)]` inside the harness module for helpers not used by every test crate):
  - `fixtures_dir()`, `payload_fixture_path(name)`, `read_payload_fixture(name)`, `transcript_fixture_path(name)`, `read_transcript_fixture(name)`, `all_payload_fixture_names()`, `all_transcript_fixture_names()`.
  - `PipedRunResult { exit_code: Option<i32>, stdout: String, stderr: String, duration: Duration }` and `run_piped(args: &[&str], stdin_bytes: &[u8]) -> PipedRunResult` executing `env!("CARGO_BIN_EXE_agy-statusline")`.
  - `strip_ansi(input: &str) -> String`: deterministic state-machine parser stripping CSI (`ESC [ ... 0x40..=0x7E`), OSC (`ESC ] ... BEL` or `ST` `ESC \`, covering OSC 8 hyperlinks), DCS/APC/PM/SOS (`ESC P`/`_`/`^`/`X` ... `ST`), and 2-byte ESC sequences.
  - `display_width(input: &str) -> usize`: strips ANSI sequences, iterates extended grapheme clusters via `unicode_segmentation::UnicodeSegmentation::graphemes(true)`, and sums terminal cell widths using `unicode_width::UnicodeWidthStr::width` (matching Wave 6's grapheme-width crate contract).
  - `assert_lines_fit_width(output: &str, terminal_width: usize) -> Result<(), String>`: splits lines (`\r\n` / `\n`) and asserts every line's `display_width` is `<= terminal_width`.
  - `assert_plain_text_title(output: &str) -> Result<(), String>`: strips at most one trailing `\r\n` or `\n`, then rejects any remaining `\r`/`\n`, any ESC (`\x1b`), or any control character (`char::is_control()`).
  - `assert_golden(snapshot_path: impl AsRef<Path>, actual: &str)`: normalizes `\r\n` -> `\n`; when `UPDATE_SNAPSHOTS=1` creates parent dirs and writes the `.snap` file; otherwise compares exact string equality and panics with an actionable diff showing expected vs. actual and the `UPDATE_SNAPSHOTS=1` hint.
  - `create_test_terminal(width: u16, height: u16) -> ratatui::Terminal<ratatui::backend::TestBackend>` plus `buffer_lines(&Buffer) -> Vec<String>` and `buffer_text(&Buffer) -> String` for clean headless TUI frame assertions in Wave 8.
- **Rationale:** Pure Rust, zero extra dependencies, zero `unsafe`, compiles in milliseconds, and directly usable across every integration test file in Waves 2–8.
- **Alternative Considered:** Placing harness helpers in `src/` under a Cargo feature flag or adding `insta` + `strip-ansi-escapes`. Rejected to keep production crate API surface and dependency tree lean in Wave 1.

### Decision 3: Golden Snapshots Baseline Strategy
- **Choice:** Commit initial `.snap` files under `tests/snapshots/replay_smoke/<fixture>.status_line.snap` and `tests/snapshots/replay_smoke/<fixture>.title.snap`. Against the Phase 1 stub binary, these snapshots record the expected empty output (`""`), while harness self-tests in `tests/replay_smoke.rs` verify non-empty snapshot matching, mismatch detection, and `UPDATE_SNAPSHOTS=1` behavior in a temporary directory.
- **Rationale:** Proves the entire golden-snapshot pipeline end-to-end in Wave 1 and establishes a clean baseline that Waves 5–7 intentionally update via `UPDATE_SNAPSHOTS=1` as real rendering lands.
- **Alternative Considered:** Skipping golden snapshots until Wave 6. Rejected because Wave 1 spec explicitly requires deterministic golden snapshot verification during payload replay.

### Decision 4: Portable Cold-Start Benchmark Script & CI Diagnostic Integration
- **Choice:** Implement `scripts/bench-cold-start.sh` as a strict POSIX/bash script (`set -euo pipefail`) that:
  1. Builds the release binary (`cargo build --release --locked`, skippable with `SKIP_BUILD=1` if already built).
  2. Benchmarks four canonical scenarios: `statusLine` (`idle.json`, `working.json`) and `--title` (`idle.json`, `working.json`).
  3. Runs `WARMUP_RUNS` (default `5`) warmup invocations and `MEASURE_RUNS` (default `50`) timed invocations per scenario using embedded `python3` (`time.perf_counter_ns()` + `subprocess.run(..., input=payload, capture_output=True)`), failing immediately if any invocation returns a non-zero exit code.
  4. Computes and prints `p50`, `p95`, and `max` in milliseconds for each scenario and overall, and fails non-zero if any scenario's `p95 >= MAX_P95_MS` (default `20`).
  5. Wire a lightweight diagnostic job/step in `.github/workflows/ci.yml` on `ubuntu-latest` and `macos-latest` running `MAX_P95_MS=100 ./scripts/bench-cold-start.sh` (generous threshold for noisy shared CI runners per Wave 1 Risk #3) while local runs default strictly to `MAX_P95_MS=20`.
- **Rationale:** `hyperfine` is not installed by default on macOS or GitHub Actions runners and still needs JSON post-processing to compute p95, whereas `python3` is preinstalled on macOS, Linux, and GitHub runners and provides exact nanosecond wall-clock timing plus per-invocation exit-code assertions with zero third-party installs.
- **Alternative Considered:** Requiring `hyperfine` or writing a separate Cargo binary benchmark target. Rejected because `hyperfine` isn't available locally and a shell+python3 script matches the exact `./scripts/bench-cold-start.sh` contract in `wave-1-runtime-packaging-harness/tasks.md`.

## Risks / Trade-offs

- **ANSI parser edge cases on exotic terminal sequences** → Mitigated by implementing standard ECMA-48 CSI/OSC/ST state transitions and covering SGR colors, 256/truecolor sequences, OSC 8 hyperlinks (both `BEL` and `ESC \` terminators), and incomplete/truncated escapes in harness self-tests.
- **Unicode grapheme width differences across terminal emulators** → Mitigated by standardizing both the harness and Wave 6 on the same `unicode-segmentation` + `unicode-width` crate versions from `Cargo.toml`.
- **Shared CI runner jitter causing spurious latency failures** → Mitigated by defaulting `./scripts/bench-cold-start.sh` to the strict `<20ms` p95 gate locally while configuring CI to run with `MAX_P95_MS=100` to catch severe regressions and verify script health without runner-noise flakes.
