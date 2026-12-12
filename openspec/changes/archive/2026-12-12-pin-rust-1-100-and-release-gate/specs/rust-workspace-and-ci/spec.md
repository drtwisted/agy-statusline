## MODIFIED Requirements

### Requirement: Compilable single-crate workspace with Wave 2-8 module boundaries
The repository SHALL build as a single binary and library Rust crate targeting Edition 2024 with MSRV 1.100.0 and exposing explicit module boundaries for configuration, ingestion, host integration, widgets, rendering, CLI routing, and interactive TUI components using pure-Rust dependencies.

#### Scenario: Building binary and library targets cleanly
- **WHEN** a developer runs the standard build and test suite against the workspace
- **THEN** both the library target and the `agy-statusline` executable compile cleanly with zero warnings under strict lint checks

#### Scenario: Enforcing pure-Rust dependencies
- **WHEN** the workspace dependency graph is resolved
- **THEN** core dependencies are pinned to pure-Rust crates without introducing C-linked native system library dependencies

### Requirement: Automated cross-platform CI quality gates
The repository SHALL include a continuous integration workflow that uses the repository's pinned Rust toolchain (`1.100.0`) to enforce formatting, strict lint rules, and automated tests across Linux, macOS, and Windows.

#### Scenario: Running quality gates on pull requests and pushes
- **WHEN** changes are pushed or opened as a pull request
- **THEN** the CI workflow executes `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` on Linux, macOS, and Windows runners using the pinned `1.100.0` toolchain
