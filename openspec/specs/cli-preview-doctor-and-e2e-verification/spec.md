# cli-preview-doctor-and-e2e-verification Specification

## Purpose

Defines the offline and payload-driven `preview` subcommand, the strictly read-only `doctor` diagnostic subcommand (human-readable and `--json`), end-to-end binary CLI integration tests across all Wave 7 modes, and `<20ms` p95 warm cold-start benchmark verification for Wave 7 Phase 3.

## Requirements

### Requirement: Offline and payload-driven preview subcommand
The CLI SHALL provide a read-only `preview` subcommand supporting mutually exclusive input flags `--scenario <idle|working|tool_confirm|high_context|error>` (defaulting to `working`), `--payload <path>`, or `--stdin`, alongside `--width <cols>`, `--title`, `--preset <name>`, and `--plain`, rendering without modifying files on disk.

#### Scenario: Previewing a built-in mock scenario with preset, width, and plain overrides
- **WHEN** a user runs `agy-statusline preview --scenario high_context --preset compact --width 80 --plain`
- **THEN** the command applies the `compact` preset in memory against the `high_context` mock context, outputs escape-free status lines fitting within 80 columns, leaves disk unmodified, and exits with code `0`

#### Scenario: Previewing a JSON payload file or stdin in statusLine and --title modes
- **WHEN** a user runs `agy-statusline preview --payload payload.json --title` or `agy-statusline preview --stdin`
- **THEN** the command ingests the supplied JSON, renders single-line plain-text title or multi-line ANSI status line output respectively, and exits with code `0`

#### Scenario: Rejecting unknown scenario, unknown preset, or conflicting input flags
- **WHEN** a user invokes `preview` with an unknown `--scenario` or `--preset` name, or passes both `--scenario` and `--payload`
- **THEN** the command writes an actionable error to `stderr` and exits non-zero (`1` for unknown preset/file errors, `2` for invalid CLI flags)

### Requirement: Strictly read-only doctor diagnostics subcommand
The CLI SHALL provide a strictly read-only `doctor [--json] [--agy-settings <path>]` subcommand inspecting four sections (`Host`, `Config`, `Environment`, `Render Timing`), emitting human-readable `[OK]`/`[WARN]`/`[ERR]` output by default or structured JSON with `--json`, surfacing Wave 4 host diagnostics verbatim, and exiting `0` on `Ok`/`Warn` or `1` when any `Error` finding exists.

#### Scenario: Diagnosing boolean statusLine misconfiguration and non-executable binary
- **WHEN** `agy-statusline doctor` inspects a host `settings.json` containing `"statusLine": true` or a broken hook command path
- **THEN** the report emits `[ERR]` findings including remediation commands and Antigravity CLI's 30-failure circuit-breaker recovery guidance, leaves disk untouched, and exits with code `1`

#### Scenario: Read-only config inspection never migrates legacy files on disk
- **WHEN** `agy-statusline doctor` inspects a legacy v0 `settings.json` or a malformed `settings.json`
- **THEN** the file bytes and parent directory remain untouched on disk, legacy v0 reports `Warn` with upgrade guidance, malformed JSON reports `Error` with Safe Config Recovery guidance, and exit code reflects error presence (`0` for `Warn`, `1` for `Error`)

#### Scenario: Structured JSON output covers all four sections and honors warning exit code
- **WHEN** `agy-statusline doctor --json` runs on a host with a healthy `statusLine`, a disabled `title` (`Warn`), valid config, and fast render timing
- **THEN** `stdout` parses as valid JSON containing `overall_severity`, `sections` (`host`, `config`, `environment`, `render_timing`), `diagnostics`, and `timing_ms`, and the command exits with code `0`

### Requirement: End-to-end binary CLI verification and cold-start latency compliance
The verification suite SHALL test the compiled `agy-statusline` binary end-to-end across piped `statusLine`, piped `--title`, interactive TTY guards, and all utility subcommands (`install`, `uninstall`, `export`, `import`, `preview`, `doctor`), and the release binary SHALL maintain warm-cache piped cold-start p95 latency strictly below 20 milliseconds.

#### Scenario: End-to-end binary workflow verification across all Wave 7 modes
- **WHEN** `cargo test --test cli_e2e` executes against the compiled binary
- **THEN** piped rendering, degraded `[!CFG]` badge behavior, `--title` purity, `preview`, `doctor` (human and `--json`), `install`/`uninstall`, `export`/`import`, and subcommand error routing under non-TTY `stdin` all pass

#### Scenario: Cold-start benchmark satisfies sub-20ms p95 budget
- **WHEN** `scripts/bench-cold-start.sh` benchmarks the release binary across idle and working `statusLine` and `--title` fixtures
- **THEN** every scenario exits `0` with measured p95 latency strictly below `20ms`
