# cli-entrypoint-and-modes Specification

## Purpose

Defines the unified CLI argument parser, deterministic mode routing across piped rendering, interactive TUI launch, and utility subcommands, circuit-breaker-safe piped execution safeguards, and non-interactive `install`, `uninstall`, `export`, `import`, `preview`, and `doctor` workflows for `agy-statusline`.

## Requirements

### Requirement: Unified CLI mode routing and TTY precedence
The CLI SHALL route explicit subcommands (`install`, `uninstall`, `export`, `import`, `preview`, `doctor`) ahead of `stdin` TTY detection; with no subcommand, `--title` SHALL select piped title mode, non-TTY `stdin` SHALL select piped `statusLine` mode, and TTY `stdin` SHALL launch the interactive TUI only when `stdout` is also a TTY (exiting `2` with an error on `stderr` if `stdout` is redirected).

#### Scenario: Explicit subcommand runs even when stdin is redirected
- **WHEN** a user or CI script runs `agy-statusline doctor` with `stdin` redirected from `/dev/null`
- **THEN** the executable runs the `doctor` subcommand instead of entering piped `statusLine` render mode

#### Scenario: Piped statusLine and title invocation without subcommand
- **WHEN** `agy` pipes JSON to non-TTY `stdin` without `--title` versus with `--title`
- **THEN** the executable routes to piped `statusLine` mode without `--title` and piped `--title` mode with `--title`

#### Scenario: Interactive TUI requires TTY stdout
- **WHEN** a user invokes `agy-statusline` with TTY `stdin` and no subcommand while `stdout` is redirected to a file or pipe
- **THEN** the executable does not initialize terminal raw mode or TUI escape sequences, prints an actionable error to `stderr`, and exits with code `2`

#### Scenario: Global config override applies across modes
- **WHEN** a caller passes `--config <path>` before or alongside a render mode or subcommand
- **THEN** configuration loading and persistence resolve `<path>` with highest precedence ahead of environment variables and platform defaults

### Requirement: Live piped statusLine and title rendering with Safe Config Recovery
In piped `statusLine` mode, the executable SHALL load configuration via Safe Config Recovery, execute demand-driven data ingestion and multi-line ANSI rendering, and prepend an ASCII-safe `[!CFG]` warning indicator to line 1 whenever configuration loading degrades; in piped `--title` mode, it SHALL emit a single plain-text line free of ANSI/control escapes and unadorned by `[!CFG]`.

#### Scenario: Piped statusLine renders ANSI multi-line output from live payload
- **WHEN** a valid Antigravity session JSON payload is piped to `stdin` without `--title`
- **THEN** the executable renders configured widgets via the ingestion and rendering engines, writes multi-line ANSI output to `stdout` bounded by `terminal_width`, and exits with code `0`

#### Scenario: Degraded configuration displays warning badge on statusLine but not title
- **WHEN** the active `settings.json` contains malformed JSON during piped `statusLine` versus piped `--title` rendering
- **THEN** the broken file on disk remains untouched, piped `statusLine` renders in-memory default output prefixed with `[!CFG]` on line 1, piped `--title` renders clean unadorned plain text, and both exit with code `0`

### Requirement: Circuit-breaker-safe piped safeguards and execution deadline
Piped `statusLine` and `--title` invocations SHALL enforce a 1,500-millisecond hard wall-clock deadline, cap `stdin` reads at 1 MiB, clamp downstream Git subprocess timeouts to the remaining deadline budget, intercept unexpected panics via stack unwinding, never initialize interactive terminal modes, and always exit with code `0`.

#### Scenario: Hung stdin or slow execution triggers deadline fallback
- **WHEN** a piped `statusLine` or `--title` invocation exceeds the 1,500-millisecond wall-clock deadline
- **THEN** the process aborts waiting, emits safe fallback output without blocking until Antigravity CLI's 5-second timeout, and exits with code `0`

#### Scenario: Malformed, empty, oversized, or invalid-flag piped inputs never fail non-zero
- **WHEN** a piped invocation receives empty input, malformed JSON, non-UTF-8 bytes, a payload exceeding 1 MiB, or invalid CLI flags on non-TTY `stdin`
- **THEN** the executable emits safe fallback output with no unhandled panic backtrace and exits with code `0`

#### Scenario: Piped execution preserves terminal isolation
- **WHEN** `agy-statusline` runs in piped `statusLine` or `--title` mode
- **THEN** `stdout` never contains alternate-screen, mouse-capture, or terminal-capability query sequences

### Requirement: Non-interactive host install and uninstall subcommands
The CLI SHALL provide `install` and `uninstall` subcommands delegating to the host integration bridge to manage Antigravity CLI's `statusLine` and `title` hooks independently or together, exposing `--status-line`, `--title`, `--all`, `--force`, `--padding`, `--stack-with-default`, `--command-strategy`, `--forward-config`, `--restore-previous`, and `--agy-settings`.

#### Scenario: Installing statusLine and title hooks with options
- **WHEN** a user runs `agy-statusline install --all --padding 1 --stack-with-default`
- **THEN** the command backs up `settings.json`, writes structured `statusLine` and `title` command objects (never booleans), prints a summary of applied changes, and exits with code `0`

#### Scenario: Refusing external hook overwrite without force
- **WHEN** `statusLine` is owned by an external command and the user runs `agy-statusline install` without `--force`
- **THEN** the command leaves `settings.json` unmodified, prints an actionable conflict message advising `--force`, and exits non-zero

#### Scenario: Uninstalling with optional restore of displaced hook
- **WHEN** a user runs `agy-statusline uninstall --status-line --restore-previous` after a forced install
- **THEN** the command restores the previously displaced `statusLine` JSON block from the sidecar store, leaves sibling hooks intact, and exits with code `0`

### Requirement: Portable configuration export and import subcommands
The CLI SHALL provide `export` (`--output <path>`) and `import` (`<path|->`, `--merge`, `--allow-custom-commands`, `--overwrite-corrupt`) subcommands backed by Wave 2 portable transfer, RFC 7396 Merge Patch, pre-import v2 `custom_command` safety inspection, and corrupt-file backup safeguards.

#### Scenario: Exporting portable configuration to stdout or file
- **WHEN** a user runs `agy-statusline export` or `agy-statusline export --output backup.json`
- **THEN** the command writes clean versioned JSON with `_local` metadata stripped and exits with code `0`

#### Scenario: Importing configuration in Replace versus Merge mode with safety guard
- **WHEN** a user runs `agy-statusline import patch.json --merge` on a snippet containing a `custom_command` widget without `--allow-custom-commands`
- **THEN** the command refuses to save the configuration, lists the detected executable widget locations on `stderr`, and exits non-zero until `--allow-custom-commands` is supplied

#### Scenario: Protecting an existing corrupt configuration on import
- **WHEN** the active `settings.json` is corrupt and `agy-statusline import valid.json` runs without `--overwrite-corrupt`
- **THEN** the command refuses to overwrite the broken file and exits non-zero; when re-run with `--overwrite-corrupt`, it creates a `.corrupt.<timestamp>.bak` backup and atomically saves the imported configuration

### Requirement: Offline and payload-driven preview subcommand
The CLI SHALL provide a `preview` subcommand supporting mutually exclusive `--scenario <name>` (default `working`), `--payload <file>`, or `--stdin`, alongside `--width <cols>`, `--title`, `--preset <name>`, and `--plain`, rendering the active or overridden configuration without modifying disk.

#### Scenario: Previewing a built-in mock scenario with width and preset overrides
- **WHEN** a user runs `agy-statusline preview --scenario high_context --preset compact --width 80`
- **THEN** the command renders the `compact` preset against the deterministic `high_context` mock context bounded to 80 columns and exits with code `0`

#### Scenario: Previewing a JSON payload file in plain title mode
- **WHEN** a user runs `agy-statusline preview --payload payload.json --title`
- **THEN** the command ingests `payload.json` and writes the single-line plain-text window title to `stdout` with exit code `0`

### Requirement: Read-only doctor diagnostics subcommand
The CLI SHALL provide a strictly read-only `doctor` subcommand reporting `Host`, `Config`, `Environment`, and `Render Timing` checks in human-readable `[OK]`/`[WARN]`/`[ERR]` sections or `--json`, surfacing Wave 4 host diagnostics (including boolean `statusLine` misconfiguration, broken command paths, remediation, and 30-failure circuit-breaker recovery hints) verbatim, exiting `0` when no `Error` findings exist and `1` otherwise.

#### Scenario: Diagnosing boolean statusLine misconfiguration and broken command path
- **WHEN** `agy-statusline doctor` inspects a host `settings.json` containing `"statusLine": true` or a non-executable hook binary
- **THEN** the output reports `Error`-severity findings with remediation and 30-failure circuit-breaker recovery guidance, leaves disk untouched, and exits with code `1`

#### Scenario: Machine-readable JSON output and healthy/warning exit status
- **WHEN** `agy-statusline doctor --json` runs on a host with a healthy `statusLine` hook and an intentionally disabled `title` hook (`Warn`)
- **THEN** `stdout` contains valid JSON enumerating all four diagnostic sections and their findings, and the process exits with code `0`

### Requirement: Atomic phase decomposition for Wave 7
Wave 7 (`wave-7-cli-entrypoint-and-modes`) SHALL decompose its implementation into three sequential atomic Phase Implementation OpenSpec changes (`wave-7-phase-1-cli-routing-piped-render-and-safeguards`, `wave-7-phase-2-host-and-config-subcommands`, and `wave-7-phase-3-preview-doctor-and-e2e-verification`).

#### Scenario: Tracking Wave 7 execution through three sequential phase handoffs
- **WHEN** Wave 7 planning completes
- **THEN** all three proposal-only `wave-7-phase-*` handoff changes exist under `openspec/changes/` and are tracked in `wave-7-cli-entrypoint-and-modes/tasks.md`
