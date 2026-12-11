# runtime-packaging-harness Specification

## Purpose

Defines the runtime execution constraints, cross-platform binary packaging expectations, cold-start latency budget, canonical payload fixture corpus, and automated replay/snapshot verification harness for `agy-statusline`.

## Requirements

### Requirement: Self-contained cross-platform executable
The system SHALL build and distribute as a single self-contained native executable per supported target platform (macOS arm64/x64, Linux x64/arm64, Windows x64) requiring no external language runtime to be installed on the user's machine.

#### Scenario: Running binary on a clean host environment
- **WHEN** a user invokes the installed `agy-statusline` executable with `--version` on a supported macOS, Linux, or Windows host without developer toolchains installed
- **THEN** the executable prints its semantic version string to `stdout` and exits with code `0`

#### Scenario: Static binary isolation on Linux
- **WHEN** the Linux release artifact is inspected or executed across standard Linux distributions
- **THEN** the executable runs without depending on host-specific runtime interpreters or dynamic third-party shared libraries

### Requirement: Sub-20ms piped cold-start latency budget
The executable SHALL maintain a p95 warm-cache cold-start latency under 20 milliseconds for piped `statusLine` and `--title` invocations using representative local payloads without external network calls.

#### Scenario: Automated cold-start latency check
- **WHEN** the cold-start benchmark suite runs repeated piped invocations of the release binary against the standard idle and working payload fixtures
- **THEN** the measured p95 wall-clock execution duration is strictly below 20 milliseconds and every invocation exits with code `0`

### Requirement: Non-intrusive piped execution isolation
When invoked in piped `statusLine` or `--title` mode, the executable SHALL NOT initialize interactive terminal modes, enter the alternate screen buffer, enable mouse capture, or emit terminal capability queries.

#### Scenario: Piped invocation in a non-TTY context
- **WHEN** a caller pipes an Antigravity session JSON payload to `stdin` with `stdout` redirected to a pipe
- **THEN** the executable produces only the rendered output on `stdout` without raw-mode side effects, alternate-screen escape sequences, or mouse-tracking control codes

### Requirement: Panic-safe unwind boundary for piped invocations
The release build configuration SHALL preserve stack unwinding across top-level piped entrypoints so unexpected runtime panics can be intercepted and converted into a circuit-breaker-safe exit code `0` fallback.

#### Scenario: Intercepting an unexpected failure in piped mode
- **WHEN** a top-level runtime safeguard catches an unexpected panic during piped rendering
- **THEN** the process avoids aborting with a non-zero signal exit code and completes gracefully with exit code `0`

### Requirement: Canonical Antigravity payload and transcript fixture corpus
The repository SHALL maintain a versioned corpus of realistic Antigravity CLI `stdin` JSON payloads and sample `transcript.jsonl` files covering nominal, edge, and degraded session states so all downstream modules can be tested offline.

#### Scenario: Fixture corpus coverage validation
- **WHEN** the test suite loads the canonical fixture corpus
- **THEN** verified fixtures exist for `idle`, `working`, `tool_use`, `tool_confirmation_pending`, `error`, narrow terminal (`40` columns), wide terminal (`160` columns), minimal omitted optional fields, non-Git VCS (`jj` and `hg`), multi-bucket quota with cost data, and valid/empty/malformed line-1 `transcript.jsonl` files

#### Scenario: Unknown forward-compatible fields in fixtures
- **WHEN** a fixture includes unrecognized top-level or nested JSON fields representing future Antigravity CLI versions
- **THEN** the payload replay harness processes the fixture cleanly without deserialization failure

### Requirement: Automated payload replay and visual snapshot harness
The test harness SHALL replay canonical fixtures into the compiled executable over `stdin` for both `statusLine` and `--title` modes, verifying exit code `0`, deterministic snapshot equality, grapheme display-width bounds against `terminal_width`, and plain-text purity for `--title`.

#### Scenario: Status line replay width and snapshot verification
- **WHEN** the replay harness invokes the compiled binary with a session fixture specifying `terminal_width`
- **THEN** every output line's ANSI-stripped grapheme display width is less than or equal to `terminal_width`, the output matches the recorded golden snapshot, and the exit code is `0`

#### Scenario: Title mode plain-text verification
- **WHEN** the replay harness invokes the compiled binary with `--title` and a session fixture
- **THEN** the output contains at most a single line with zero ANSI escape sequences or terminal control characters and exits with code `0`

#### Scenario: Interactive TUI headless frame testing support
- **WHEN** downstream TUI tests instantiate the harness's headless terminal test backend
- **THEN** they can render virtual frames at configurable dimensions and inspect rendered cells without attaching to a real TTY

### Requirement: Multi-channel release packaging and checksum verification
The release pipeline SHALL publish prebuilt archives for macOS (arm64, x64), Linux (x64, arm64), and Windows (x64) with SHA256 checksums, shell and PowerShell install scripts, a Homebrew formula, and native package-manager distribution metadata.

#### Scenario: Verifying release artifacts and checksums
- **WHEN** a versioned release build completes
- **THEN** platform archives, a matching `SHA256SUMS.txt` manifest, installer scripts, a Homebrew formula, and package-registry metadata are produced for the release version

#### Scenario: Reproducible dry-run packaging validation
- **WHEN** a maintainer runs the local packaging verification check
- **THEN** archive metadata, package manifest fields, and version consistency are validated without requiring publication credentials

### Requirement: Wave 1 atomic phase handoff decomposition
The Wave 1 investigation SHALL decompose its implementation into atomic OpenSpec changes named `wave-1-phase-<number>-<phase-title>` covering workspace and CI setup, the payload replay and benchmark harness, and multi-channel release packaging.

#### Scenario: Reviewing scaffolded Wave 1 phase changes
- **WHEN** a developer inspects active OpenSpec changes after Wave 1 investigation completes
- **THEN** each Wave 1 implementation phase appears as an independent OpenSpec change following the `wave-1-phase-<number>-<phase-title>` naming convention
