# Tasks

## 1. Canonical Antigravity Fixture Corpus

- [x] 1.1 Create all 11 canonical Antigravity JSON payload fixtures under `tests/fixtures/payloads/` (`idle.json`, `working.json`, `tool_use.json`, `tool_confirmation_pending.json`, `error.json`, `narrow_terminal_40.json`, `wide_terminal_160.json`, `minimal_omitted_fields.json`, `non_git_vcs_jj.json`, `non_git_vcs_hg.json`, and `quota_buckets_and_cost.json`), including realistic Antigravity CLI fields and forward-compatible unknown top-level and nested fields; verify every file parses cleanly as valid JSON.
- [x] 1.2 Create all 3 canonical transcript fixtures under `tests/fixtures/transcripts/` (`valid_line1.jsonl` containing a line-1 record with `step_index: 0` and `created_at`, `empty.jsonl`, and `malformed_line1.jsonl`); verify the three files match the valid, empty, and malformed line-1 scenarios.

## 2. Reusable Integration Test Harness & Smoke Suite

- [x] 2.1 Implement `tests/harness/mod.rs` with fixture path/loader helpers, `run_piped` subprocess runner (`exit_code`, `stdout`, `stderr`, `duration`), `strip_ansi` (CSI, OSC/OSC-8 hyperlinks, ESC sequences), `display_width` (`unicode-segmentation` + `unicode-width`), `assert_lines_fit_width`, `assert_plain_text_title`, `assert_golden` (`UPDATE_SNAPSHOTS=1` refresh), and headless Ratatui `TestBackend` helpers (`create_test_terminal`, `buffer_lines`, `buffer_text`); verify clean compilation under `cargo clippy --all-targets -- -D warnings`.
- [x] 2.2 Implement `tests/replay_smoke.rs` and commit initial baseline `.snap` files under `tests/snapshots/replay_smoke/` verifying fixture corpus coverage and forward-compatible unknown fields, end-to-end piped replay of all 11 payloads in `statusLine` and `--title` modes (exit code `0`, empty `stderr`, `terminal_width` bounds, title purity, golden snapshot match), and harness self-tests (ANSI/OSC-8/CJK/emoji width, invalid title rejection, golden mismatch and `UPDATE_SNAPSHOTS=1` refresh in a temp dir, headless `TestBackend` frame rendering); verify with `cargo test --test replay_smoke`.

## 3. Automated Cold-Start Benchmark Gate & CI Diagnostics

- [x] 3.1 Create executable `scripts/bench-cold-start.sh` that builds the release binary (unless `SKIP_BUILD=1`), runs `WARMUP_RUNS` (default `5`) warmup and `MEASURE_RUNS` (default `50`) timed piped invocations against `idle.json` and `working.json` in both `statusLine` and `--title` modes via portable `python3`, enforces exit code `0` on every invocation, prints `p50`/`p95`/`max` timings in milliseconds, and exits non-zero if any scenario's `p95 >= MAX_P95_MS` (default `20`); verify `./scripts/bench-cold-start.sh` passes locally with p95 strictly under `20ms`.
- [x] 3.2 Add a diagnostic cold-start benchmark step to `.github/workflows/ci.yml` for Unix runners (`ubuntu-latest`, `macos-latest`) using `MAX_P95_MS=100`, and verify all local quality and OpenSpec gates pass (`cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, `./scripts/bench-cold-start.sh`, `openspec validate wave-1-phase-2-payload-replay-harness --strict`).

## Workflow follow-up

- Run independent Step 2 verification (`VERDICT: PASS`) on the final workspace state.
- Sync `payload-replay-harness` to `openspec/specs/`, archive `wave-1-phase-2-payload-replay-harness`, and mark Task `2.2` done in `openspec/changes/wave-1-runtime-packaging-harness/tasks.md`.
- Present the Step 4 Commit Plan and wait for user approval before committing.
