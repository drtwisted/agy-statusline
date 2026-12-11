# payload-replay-harness Specification

## Purpose

Defines the versioned Antigravity CLI payload and transcript fixture corpus, the reusable subprocess replay, width, title-purity, golden-snapshot, and headless TUI verification harness, and the automated sub-20ms piped cold-start benchmark gate.

## Requirements

### Requirement: Canonical Antigravity payload fixture corpus
The repository SHALL provide a versioned corpus of realistic Antigravity CLI `stdin` JSON payload fixtures covering nominal, edge, minimal, non-Git VCS, multi-bucket quota, and forward-compatible schema scenarios so downstream modules can be verified offline.

#### Scenario: Required payload scenarios are present and valid JSON
- **WHEN** the test suite loads the canonical payload fixture directory
- **THEN** valid JSON fixtures exist for `idle`, `working`, `tool_use`, `tool_confirmation_pending`, `error`, narrow terminal (`40` columns), wide terminal (`160` columns), minimal omitted optional fields, non-Git VCS (`jj` and `hg`), and multi-bucket quota with cost data

#### Scenario: Forward-compatible unknown fields are included
- **WHEN** the test suite inspects fixtures representing future Antigravity CLI payload versions
- **THEN** at least one payload fixture contains unrecognized top-level and nested JSON fields and is replayed without failure

### Requirement: Canonical transcript line-1 fixture corpus
The repository SHALL provide sample `transcript.jsonl` fixtures covering valid line-1 session metadata, empty files, and malformed line-1 content for offline verification of O(1) session-start readers.

#### Scenario: Required transcript fixtures are present
- **WHEN** the test suite loads the canonical transcript fixture directory
- **THEN** fixtures exist for a valid line-1 JSONL record with `step_index: 0` and `created_at`, an empty file, and a malformed line-1 file

### Requirement: Subprocess piped payload replay execution
The test harness SHALL replay arbitrary fixture bytes into the compiled `agy-statusline` executable over piped `stdin` for both default `statusLine` and `--title` invocations and return the exit status, captured `stdout`, captured `stderr`, and elapsed wall-clock duration.

#### Scenario: Replaying all canonical fixtures in status line mode
- **WHEN** the replay harness invokes the compiled binary with no mode flags and each canonical payload fixture on `stdin`
- **THEN** every invocation completes with exit code `0`, empty `stderr`, valid UTF-8 `stdout`, and a recorded execution duration

#### Scenario: Replaying all canonical fixtures in title mode
- **WHEN** the replay harness invokes the compiled binary with `--title` and each canonical payload fixture on `stdin`
- **THEN** every invocation completes with exit code `0`, empty `stderr`, valid UTF-8 `stdout`, and a recorded execution duration

### Requirement: ANSI stripping and grapheme display-width verification
The test harness SHALL strip ANSI terminal escape sequences (including CSI SGR codes and OSC hyperlinks) and compute grapheme-cluster terminal display width so every rendered output line can be verified against a payload's `terminal_width`.

#### Scenario: Measuring visible width of styled Unicode output
- **WHEN** the width checker evaluates output containing ANSI CSI color codes, OSC 8 hyperlinks, wide CJK or emoji graphemes, and combining characters
- **THEN** escape sequences contribute zero width, grapheme clusters report their terminal cell width, and lines exceeding `terminal_width` fail verification while compliant lines pass

#### Scenario: Enforcing terminal width bounds during payload replay
- **WHEN** the replay harness verifies `statusLine` output for any payload fixture declaring `terminal_width`
- **THEN** every rendered line's ANSI-stripped display width is less than or equal to the fixture's `terminal_width`

### Requirement: Plain-text title purity verification
The test harness SHALL verify that `--title` output is single-line plain text containing no ANSI escape sequences or terminal control characters.

#### Scenario: Validating compliant and non-compliant title output
- **WHEN** the title validator inspects single-line plain text (with or without one trailing newline)
- **THEN** validation succeeds, whereas output containing embedded newlines, ANSI CSI/OSC sequences, or control characters fails validation

### Requirement: Deterministic golden snapshot verification
The test harness SHALL compare rendered output against committed golden snapshot files and fail with a clear mismatch report on drift unless explicit snapshot refresh mode is enabled.

#### Scenario: Matching and refreshing golden snapshots
- **WHEN** snapshot verification runs with default environment settings
- **THEN** matching output passes and mismatched or missing snapshots fail, whereas running with `UPDATE_SNAPSHOTS=1` writes the normalized output to the snapshot file and succeeds

### Requirement: Headless TUI frame testing backend
The test harness SHALL provide a headless virtual terminal helper capable of rendering Ratatui frames at configurable dimensions and inspecting rendered cell text without attaching to a real TTY.

#### Scenario: Rendering and inspecting a virtual TUI frame headlessly
- **WHEN** a test creates a headless test terminal at a configured width and height and draws a frame
- **THEN** the test can inspect rendered rows and cells deterministically in a non-TTY environment

### Requirement: Automated sub-20ms piped cold-start latency gate
The repository SHALL include an automated benchmark script that builds the release binary, performs warmup runs, measures repeated piped invocations for `statusLine` and `--title` modes, reports p50/p95/max latency, and fails if any invocation exits non-zero or p95 latency meets or exceeds the configured threshold (defaulting to 20 milliseconds).

#### Scenario: Running the release cold-start benchmark locally
- **WHEN** a developer runs the cold-start benchmark script against the release binary with canonical `idle` and `working` payloads
- **THEN** every warmup and measured invocation exits with code `0`, p50/p95/max timings in milliseconds are printed, and the script exits `0` only when p95 is strictly below the configured threshold

#### Scenario: Recording cold-start benchmark diagnostics in CI
- **WHEN** continuous integration runs on Unix runners
- **THEN** the workflow executes the cold-start benchmark script to verify script health and record latency diagnostics without flaking on shared-runner jitter
