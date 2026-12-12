# rust-workspace-and-ci Specification

## Purpose

Defines the baseline single-crate Rust workspace, module boundaries, release unwind safety, non-intrusive piped stub executable behavior, and cross-platform CI quality gates for `agy-statusline`.

## Requirements

### Requirement: Compilable single-crate workspace with Wave 2-8 module boundaries
The repository SHALL build as a single binary and library Rust crate targeting Edition 2024 with MSRV 1.100.0 and exposing explicit module boundaries for configuration, ingestion, host integration, widgets, rendering, CLI routing, and interactive TUI components using pure-Rust dependencies.

#### Scenario: Building binary and library targets cleanly
- **WHEN** a developer runs the standard build and test suite against the workspace
- **THEN** both the library target and the `agy-statusline` executable compile cleanly with zero warnings under strict lint checks

#### Scenario: Enforcing pure-Rust dependencies
- **WHEN** the workspace dependency graph is resolved
- **THEN** core dependencies are pinned to pure-Rust crates without introducing C-linked native system library dependencies

### Requirement: Release profile preserves stack unwinding
The release build profile SHALL optimize for compact binary size and fast startup while retaining stack unwinding so top-level runtime safeguards can intercept unexpected panics in piped mode.

#### Scenario: Inspecting release profile unwind and optimization settings
- **WHEN** the release profile configuration is read from the crate manifest
- **THEN** it specifies compact size optimization, thin LTO, single codegen unit, symbol stripping, and `panic = "unwind"`

#### Scenario: Catching an unexpected panic in piped execution
- **WHEN** an unexpected panic occurs inside a piped execution boundary
- **THEN** the top-level unwind boundary catches the panic and exits cleanly with status code `0` instead of aborting non-zero

### Requirement: Non-intrusive piped stub executable
The stub executable SHALL support `--version` and piped `stdin` execution for both default status-line mode and `--title` mode without initializing interactive terminal modes or failing on valid, empty, or malformed piped input.

#### Scenario: Reporting semantic version
- **WHEN** a caller invokes `agy-statusline --version`
- **THEN** the process prints the package name and semantic version string to `stdout` and exits with code `0`

#### Scenario: Handling piped status-line invocation
- **WHEN** a caller pipes session JSON (or empty/arbitrary input) to `stdin` with `stdout` redirected to a pipe
- **THEN** the process completes with exit code `0` and emits no alternate-screen, raw-mode, or mouse-tracking control sequences

#### Scenario: Handling piped title invocation
- **WHEN** a caller invokes `agy-statusline --title` with piped `stdin`
- **THEN** the process completes with exit code `0` and emits at most a single plain-text line with zero ANSI escape sequences or control characters

#### Scenario: Isolating interactive TUI setup from piped execution
- **WHEN** piped status-line or `--title` execution runs in a non-TTY context
- **THEN** interactive terminal initialization paths are never invoked

### Requirement: Automated cross-platform CI quality gates
The repository SHALL include a continuous integration workflow that uses the repository's pinned Rust toolchain (`1.100.0`) to enforce formatting, strict lint rules, and automated tests across Linux, macOS, and Windows.

#### Scenario: Running quality gates on pull requests and pushes
- **WHEN** changes are pushed or opened as a pull request
- **THEN** the CI workflow executes `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` on Linux, macOS, and Windows runners using the pinned `1.100.0` toolchain
