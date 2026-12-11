# Design

## Context

See `proposal.md` for motivation and parent design context in `openspec/changes/round-1-runtime-packaging-harness/design.md`.

The repository currently contains only OpenSpec planning artifacts under `openspec/` and no Rust source files, manifests, or CI workflows. Local toolchain verification confirms `rustc 1.92.0` and `cargo 1.92.0` are installed. Phase 1 establishes the compilable Rust crate foundation and automated quality gates so Phase 2 (payload replay harness and cold-start benchmark) and Rounds 2–8 can build directly against stable module boundaries.

## Goals / Non-Goals

**Goals:**
- Initialize a clean single-crate binary + library Rust package (`agy-statusline`, Edition 2024, `rust-version = "1.85.0"`) with minimal-feature pure-Rust dependencies.
- Establish the 7 domain module boundaries (`config`, `ingest`, `host`, `widgets`, `render`, `cli`, `tui`) corresponding to Rounds 2–8, keeping all `ratatui`/`crossterm` terminal setup strictly isolated inside `src/tui/`.
- Configure `[profile.release]` (`opt-level = "s"`, `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "unwind"`) and wire a top-level `std::panic::catch_unwind` boundary in `src/main.rs` / `src/cli/` so piped invocations always preserve exit code `0`.
- Implement a minimal piped-safe stub CLI supporting `--version`, default piped `stdin` status-line mode, and `--title` piped mode, plus unit/integration tests proving non-zero-free exit and escape-sequence absence.
- Add `rustfmt.toml`, `.gitignore`, and `.github/workflows/ci.yml` enforcing formatting, Clippy (`-D warnings`), and tests on Linux, macOS, and Windows.

**Non-Goals:**
- Implementing domain logic from Rounds 2–8 (settings schema, Git/transcript collectors, host `settings.json` bridge, built-in widgets, full ANSI layout engine, subcommands beyond stub flags, or interactive TUI screens).
- Creating the canonical payload fixture corpus, replay harness, or cold-start benchmark script (deferred to `round-1-phase-2-payload-replay-harness`).
- Configuring release cross-compilation matrices, installers, or Homebrew formulas (deferred to `round-1-phase-3-release-packaging-channels`).

## Decisions

### Decision 1: Single-Crate Binary + Library Layout (`src/lib.rs` + `src/main.rs`)
- **Choice:** Expose all 7 domain modules publicly from `src/lib.rs` and keep `src/main.rs` as a thin entrypoint delegating to `agy_statusline::cli::run_with_panic_guard()`.
- **Rationale:** Allows integration tests (and Phase 2's replay harness) to test both the compiled binary over `stdin`/`stdout` and internal library helpers without workspace boilerplate.
- **Alternative Considered:** Multi-crate Cargo workspace (`crates/core`, `crates/tui`, `crates/cli`). Rejected per Round 1 design because shared types evolve tightly across Rounds 2–8.

### Decision 2: Pure-Rust Minimal-Feature Dependency Set
- **Choice:** Declare the core dependency pins in `Cargo.toml`:
  - `serde = { version = "1", features = ["derive"] }`
  - `serde_json = "1"`
  - `clap = { version = "4", default-features = false, features = ["std", "derive", "help", "usage"] }`
  - `ratatui = { version = "0.29", default-features = false, features = ["crossterm"] }`
  - `crossterm = { version = "0.28", default-features = false, features = ["events"] }`
  - `unicode-width = "0.2"`
  - `unicode-segmentation = "1"`
- **Rationale:** Matches Round 1's pure-Rust, zero-C-dependency requirement for effortless static Linux musl builds in Phase 3, while trimming unused default features (`clap` color/suggestions overhead, `ratatui` unused backends/widgets) to keep compile times and binary size lean. Note: verify compatible `ratatui`/`crossterm` version pairing at resolution time (e.g., `ratatui 0.29` pairs with `crossterm 0.28` or `ratatui 0.30` pairs with `crossterm 0.29`; keep versions aligned to avoid duplicate `crossterm` copies in `Cargo.lock`).
- **Alternative Considered:** Enabling default features on all crates. Rejected because it pulls unnecessary optional backends and formatting features, bloating binary size and compile time.

### Decision 3: Strict TUI Isolation & Zero-Crash Piped Boundary
- **Choice:**
  - `src/tui/mod.rs` is the sole module permitted to interact with `ratatui` and `crossterm` terminal state. In Phase 1 it exposes a placeholder `run_workbench()` entrypoint that does not touch raw mode/alternate screen unless explicitly invoked in interactive TTY mode (and returns a clear stub message / no-op until Round 8).
  - `src/cli/mod.rs` parses `--title` and standard `--version` / `--help` via `clap`. When `stdin` is piped (not a TTY) or `--title` is passed, it drains `stdin` safely without assuming valid UTF-8/JSON and returns `ExitCode::SUCCESS` without emitting ANSI control sequences.
  - `run_with_panic_guard` wraps execution in `std::panic::catch_unwind` (preserving `panic = "unwind"` in `[profile.release]`) and converts any caught panic during piped execution into `ExitCode::SUCCESS`, installing a silent panic hook in piped mode so unexpected panics never corrupt `stdout` or trip Antigravity's 30-failure circuit breaker.
- **Rationale:** Guarantees non-intrusive piped execution from commit 1 and directly validates the `panic = "unwind"` invariant with a dedicated unit test.
- **Alternative Considered:** Handling panics only in Round 7. Rejected because Round 1's spec explicitly requires `panic = "unwind"` and a zero-crash piped stub binary in Phase 1.

### Decision 4: Cross-Platform CI Workflow (`.github/workflows/ci.yml`)
- **Choice:** Configure GitHub Actions on `push` (to `main`) and `pull_request` with:
  - A fast `fmt` job running `cargo fmt --all -- --check` on `ubuntu-latest`.
  - A matrix `check-and-test` job across `ubuntu-latest`, `macos-latest`, and `windows-latest` running `cargo clippy --all-targets -- -D warnings` and `cargo test --all-targets`.
  - Cargo caching (`Swatinem/rust-cache@v2`) and `dtolnay/rust-toolchain@stable` with `rustfmt` and `clippy` components.
- **Rationale:** Catches formatting, platform-specific Clippy warnings (e.g. Windows path/TTY differences), and test regressions early on all three supported OS families.

## Risks / Trade-offs

- **Duplicate `crossterm` versions if `ratatui` and direct `crossterm` pin mismatch** -> Mitigated by matching `crossterm`'s minor version directly to the resolved `ratatui` crate version and verifying `Cargo.lock` contains only one `crossterm` version.
- **Unused dependency warnings from Clippy before Rounds 2–8 consume all crates** -> Mitigated by configuring clean crate-level lints (`workspace`/crate `[lints.clippy]`) without enabling `unused_crate_dependencies` prematurely, and exercising core crates minimally where appropriate (e.g., `clap` in `cli`, `ratatui`/`crossterm` types in `tui` module boundary).
- **Interactive invocation on a TTY during Phase 1** -> Mitigated by having the Phase 1 stub exit cleanly with code `0` and a brief placeholder notice on `stderr` when invoked interactively without piped `stdin`, leaving `stdout` clean.
