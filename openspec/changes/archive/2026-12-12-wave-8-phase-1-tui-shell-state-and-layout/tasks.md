# Tasks

## 1. Core State, Render Bridge, and Responsive Chrome

- [x] 1.1 Implement `src/tui/app.rs` (`WorkbenchApp`, `WorkbenchTab`, `WorkbenchSection`, `WorkbenchPrefs`, bounded depth-100 `HistoryStack`, dirty tracking, `_local.workbench` read/write helpers, and undoable status-line actions `+Line`/`-Line`/`Clone`/`Clear`) and verify unit tests cover dirty tracking, undo/redo bounds, preference defaults/round-trip/portable-export stripping, and line management invariants
- [x] 1.2 Implement `src/tui/render_bridge.rs` converting Wave 6 `ColorSpec`, `StyledRun`, `RenderedLine`, and `RenderedStatusLine` into Ratatui `Color`, `Span`, and `Line` values honoring `ResolvedColorLevel` downsampling, and verify unit tests cover Basic 16, ANSI 256, RGB, bold/dim modifiers, downsampling, and exact plain-text fidelity
- [x] 1.3 Implement responsive breakpoint geometry in `src/tui/layout.rs` (`>=150` 3-col split, `100..149` 2-col split with `>=38`-col inspector, `70..99` 2-col + overlay inspector, `<70` 1-col + overlay, `<40x12` resize guard) and live chrome rendering in `src/tui/chrome.rs` (Top Window Title preview, Top Mode/Mock State strip, persistent `F8` degraded banner, middle workspace frames, Bottom Live Status Line preview with line actions, Footer shortcut bar), and verify unit tests cover all breakpoints and non-overlapping rect invariants

## 2. Terminal Lifecycle, CLI Wiring, and Headless Integration Verification

- [x] 2.1 Implement panic-safe RAII `TerminalGuard`, interactive event loop, and headless rendering/event entrypoints in `src/tui/mod.rs` and wire `--config` and `CliEnv` forwarding from `src/cli/mod.rs` (keeping CLI unit tests TTY-free via an injectable launcher), and verify unit tests cover guard teardown ordering/panic safety and CLI interactive routing without piped-mode leakage
- [x] 2.2 Add headless `ratatui::backend::TestBackend` integration tests in `tests/tui_shell_and_layout.rs` exercising `160x45`, `120x35`, `80x24`, `60x20`, and `36x10` viewports, live mock-state switching across title and bottom bar previews, undo/redo and line actions, `_local.workbench` round-trip and portable-export stripping, and `F8` degraded-config banner rendering; verify `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` all pass cleanly
