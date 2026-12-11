# Proposal

## Why

Round 1 (`round-1-runtime-packaging-harness`) selected **Rust + Ratatui + Crossterm** (Edition 2024, MSRV `1.85.0`) as the unified-binary stack for `agy-statusline`. Before the payload replay harness (Phase 2) or feature rounds (Rounds 2–8) can land code, the repository needs a clean, compilable Rust crate with architectural module boundaries, a size/speed-tuned release profile that preserves `panic = "unwind"` for circuit-breaker safety, a minimal piped stub binary, and automated lint/test CI.

## What Changes

- Initialize the `agy-statusline` Rust binary + library crate (`Cargo.toml`, `src/lib.rs`, `src/main.rs`, `rustfmt.toml`, `.gitignore`).
- Configure core dependency pins (`serde`, `serde_json`, `clap`, `ratatui` with minimal features, `crossterm`, `unicode-width`, `unicode-segmentation`) enforcing pure-Rust dependencies with zero C-linked libraries.
- Configure `[profile.release]` (`opt-level = "s"`, `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "unwind"`) so Round 7's `std::panic::catch_unwind` safeguard remains functional in release builds.
- Scaffold clean module boundaries matching Rounds 2–8 (`src/config/`, `src/ingest/`, `src/host/`, `src/widgets/`, `src/render/`, `src/cli/`, `src/tui/`), strictly isolating TUI terminal setup inside `src/tui/`.
- Implement a minimal piped-safe stub executable supporting `--version` and piped `stdin` (`statusLine` and `--title` flags) that exits `0` without initializing raw mode, alternate screen, or mouse capture.
- Add `.github/workflows/ci.yml` running `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` across Linux, macOS, and Windows.

## Capabilities

### New Capabilities
- `rust-workspace-and-ci`: Compilable single-crate Rust workspace, Round 2–8 module layout, release profile with unwind safety, non-intrusive piped stub executable, and cross-platform CI quality gates.

### Modified Capabilities

## Impact

- Parent round reference: `openspec/changes/round-1-runtime-packaging-harness/`.
- Parent architecture reference: `openspec/changes/agy-statusline-architecture/`.
- Unblocks `round-1-phase-2-payload-replay-harness` and all downstream implementation phases in Rounds 2–8.
