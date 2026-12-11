# Tasks

## 1. Crate Manifest & Workspace Configuration

- [x] 1.1 Create `Cargo.toml` (Edition 2024, `rust-version = "1.85.0"`, pure-Rust minimal-feature core dependencies, `[profile.release]` with `opt-level = "s"`, `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "unwind"`), `rustfmt.toml`, and `.gitignore`; verify manifest resolves cleanly with no duplicate `crossterm` versions or C-linked native dependencies

## 2. Architectural Module Skeleton

- [x] 2.1 Create `src/lib.rs` and Round 2–8 module boundaries (`src/config/mod.rs`, `src/ingest/mod.rs`, `src/host/mod.rs`, `src/widgets/mod.rs`, `src/render/mod.rs`, `src/cli/mod.rs`, `src/tui/mod.rs`) isolating all `ratatui`/`crossterm` usage inside `src/tui/`; verify `cargo check --all-targets` succeeds without warnings

## 3. Piped-Safe Stub Binary & Panic Guard

- [x] 3.1 Implement `src/main.rs` and `src/cli/mod.rs` supporting `--version`, default piped `stdin` status-line mode, and `--title` plain-text mode wrapped in a top-level `std::panic::catch_unwind` guard that exits `0` without initializing interactive terminal modes; add unit and integration tests for `--version`, piped status-line, piped `--title`, malformed/empty stdin, and panic recovery, and verify `cargo test` passes

## 4. Cross-Platform CI Workflow

- [x] 4.1 Add `.github/workflows/ci.yml` running `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --all-targets` across `ubuntu-latest`, `macos-latest`, and `windows-latest`; verify workflow configuration and confirm all local quality gates (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) pass

## 5. End-to-End Phase Verification

- [x] 5.1 Verify release build (`cargo build --release`) succeeds with `panic = "unwind"`, smoke-test the release binary with `--version` and piped `stdin` (`statusLine` and `--title`), and confirm `openspec validate round-1-phase-1-rust-workspace-and-ci --strict` passes

## Workflow follow-up

- Mark Task 2.1 complete in `openspec/changes/round-1-runtime-packaging-harness/tasks.md` after all tracked tasks above pass.
- Archive `round-1-phase-1-rust-workspace-and-ci` once reviewed and accepted.
