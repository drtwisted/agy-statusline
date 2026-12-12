# cli-routing-and-piped-render Specification

## Purpose

Defines the unified CLI parser, deterministic TTY and subcommand mode routing, live piped `statusLine` and `--title` rendering pipeline with Safe Config Recovery `[!CFG]` indicator, 1,500ms hard execution deadline, 1 MiB `stdin` cap, panic-unwind safeguard, and live binary replay snapshot verification for Wave 7 Phase 1.

## Requirements

### Requirement: Deterministic CLI parsing and mode routing precedence
The CLI SHALL accept global `--config <path>`, `--title`, `--version`, `--help`, and explicit subcommands, routing explicit subcommands ahead of `stdin` TTY detection; with no subcommand, `--title` SHALL select piped title mode, non-TTY `stdin` SHALL select piped `statusLine` mode, TTY `stdin` with TTY `stdout` SHALL invoke the interactive TUI entrypoint, and TTY `stdin` with non-TTY `stdout` SHALL write an error to `stderr` and exit `2`.

#### Scenario: Subcommand takes precedence over redirected stdin
- **WHEN** a caller invokes `agy-statusline` with a recognized subcommand while `stdin` is not a TTY
- **THEN** mode resolution selects the subcommand instead of piped `statusLine` render mode

#### Scenario: No subcommand routes cleanly across piped and TTY combinations
- **WHEN** `agy-statusline` runs without a subcommand under `(non-TTY stdin, no --title)`, `(--title, any TTY)`, `(TTY stdin, TTY stdout)`, and `(TTY stdin, non-TTY stdout)`
- **THEN** those invocations route to piped `statusLine`, piped `--title`, interactive TUI launch, and exit-code-`2` error on `stderr`, respectively

#### Scenario: Global --config override applies to piped render modes
- **WHEN** a caller runs `agy-statusline --config /path/to/custom.json` with piped JSON on `stdin`
- **THEN** piped rendering loads configuration from `/path/to/custom.json` ahead of environment variables and platform defaults

### Requirement: Live piped statusLine and --title rendering with Safe Config Recovery
In piped `statusLine` mode, the executable SHALL load configuration via Safe Config Recovery, run demand-driven ingestion and multi-line ANSI rendering, and prepend an ASCII-safe `[!CFG]` indicator on line 1 when configuration loading degrades; in piped `--title` mode, it SHALL output a single plain-text line with zero ANSI or control escape sequences and no `[!CFG]` prefix.

#### Scenario: Valid piped payload renders multi-line ANSI statusLine and plain title
- **WHEN** a valid Antigravity session JSON payload is piped without `--title` versus with `--title`
- **THEN** `statusLine` emits rendered widget output fitting `terminal_width` and `--title` emits a single plain-text line free of ANSI/control characters, both exiting with code `0` and empty `stderr`

#### Scenario: Degraded configuration injects [!CFG] on statusLine line 1 only
- **WHEN** the resolved configuration file contains invalid JSON during piped `statusLine` versus piped `--title` rendering
- **THEN** the file on disk is untouched, `statusLine` renders in-memory defaults prefixed with `[!CFG]` on line 1 within `terminal_width`, `--title` omits `[!CFG]`, and both exit with code `0`

### Requirement: Hard execution deadline, stdin cap, panic boundary, and terminal isolation
Piped `statusLine` and `--title` execution SHALL cap `stdin` reads at 1 MiB, enforce a 1,500-millisecond wall-clock deadline (clamping downstream Git timeouts to remaining budget), intercept unexpected panics via stack unwinding, exit `0` on malformed/empty/oversized/invalid-flag piped invocations, and never emit alternate-screen, mouse-capture, or terminal-query escape sequences.

#### Scenario: Slow stdin or stalled pipeline honors hard deadline and exits zero
- **WHEN** a piped render invocation exceeds its configured wall-clock deadline (1,500ms default)
- **THEN** execution stops waiting, emits safe fallback output without blocking until Antigravity CLI's 5-second timeout, and exits with code `0`

#### Scenario: Oversized, malformed, non-UTF-8, or invalid-flag piped inputs exit zero safely
- **WHEN** a non-TTY piped invocation receives >1 MiB on `stdin`, malformed JSON, non-UTF-8 bytes, empty input, or unrecognized CLI flags
- **THEN** the process does not panic or emit stderr stack traces and exits with code `0`

#### Scenario: Live piped output never contains terminal-control sequences
- **WHEN** the binary renders any canonical payload fixture in piped `statusLine` or `--title` mode
- **THEN** `stdout` never contains alternate-screen (`\x1b[?1049h`/`l`), mouse-tracking (`\x1b[?1000h`..`\x1b[?1006h`), or device/cursor query sequences (`\x1b[6n`, `\x1b[c`)

### Requirement: Live binary payload replay and deterministic snapshot verification
The payload replay test suite SHALL invoke the compiled binary across all 11 canonical fixtures under deterministic config and color environment isolation, asserting exit code `0`, empty `stderr`, `terminal_width` compliance, plain-text `--title` purity, absence of terminal-control sequences, and byte-exact golden snapshots.

#### Scenario: Replaying all 11 canonical fixtures in statusLine and --title modes
- **WHEN** `tests/replay_smoke.rs` replays all 11 payload fixtures against the compiled `agy-statusline` binary with isolated deterministic environment settings
- **THEN** every fixture produces live rendered output matching its committed golden snapshot with exit code `0`, valid display widths, and plain-text `--title` compliance
