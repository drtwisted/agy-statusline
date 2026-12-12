# Proposal

## Why

The interactive workbench TUI needs a rock-solid, panic-safe terminal lifecycle, CLI wiring (`--config` and `CliEnv`), core application state with undo/redo and `_local.workbench` preferences, a 1:1 `StyledRun`-to-Ratatui rendering bridge, and responsive split-pane chrome before individual editing panels and dialogs are layered on top.

## What Changes

- **Terminal Lifecycle & CLI Wiring (`src/tui/mod.rs`, `src/cli/mod.rs`):**
  - Implement panic-safe RAII `TerminalGuard` managing `crossterm` raw mode, alternate screen, and SGR mouse capture strictly inside `src/tui/`.
  - Pass optional `--config` path and `CliEnv` from `src/cli/mod.rs` (`ExecutionMode::InteractiveTui`) into `tui::run_workbench(...)`.
- **Core State, History & Local Prefs (`src/tui/app.rs`):**
  - Implement `WorkbenchApp` holding active `Config`, last-saved `Config` for dirty tracking, bounded undo/redo history stack (depth 100), `ConfigStatus` (including `Degraded(ConfigDiagnostic)`), active tab (`StatusLine`, `WindowTitle`, `Themes`, `Host`), active `MockScenario`, active section focus (`1`–`4`), and `_local.workbench` preference helpers (`welcome_dismissed`, `drag_and_drop`, `hover_feedback`).
- **Render Bridge & Responsive Layout (`src/tui/render_bridge.rs`, `src/tui/layout.rs`, `src/tui/chrome.rs`):**
  - Convert Wave 6 `StyledRun` / `ColorSpec` into `ratatui::text::Span` with 1:1 color/bold/dim fidelity.
  - Implement responsive column breakpoints (`>=150` 3-col split, `100..149` 2-col split, `70..99` 2-col + overlay Inspector, `<70` 1-col + overlay Inspector, `<40x12` resize guard).
  - Render Top Window Title preview, Top Mode & Mock State strip, persistent `F8` degraded-config warning banner, Bottom Live Status Line preview bar with line management actions (`+Line`, `-Line`, `Clone`, `Clear`), and Footer shortcut bar.
- **Headless Tests (`tests/tui_shell_and_layout.rs`):**
  - Deterministic `ratatui::backend::TestBackend` unit/integration tests covering breakpoints (`160x45`, `120x35`, `80x24`, `60x20`, `36x10`), mock state switching, undo/redo, `_local.workbench` round-trip, and degraded-config banner rendering.

## Capabilities

### New Capabilities
- `tui-shell-state-and-layout`: Panic-safe TUI lifecycle, `WorkbenchApp` state/undo/redo/`_local` prefs, `StyledRun` -> Ratatui bridge, responsive layout engine, and live preview chrome.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-8-interactive-workbench-tui/`.
- Depends on: Waves 1–7 (`src/config/`, `src/widgets/`, `src/render/`, `src/cli/mod.rs`).
- Consumed by: `wave-8-phase-2-gallery-inspector-and-mouse-interaction`, `wave-8-phase-3-settings-window-and-workbench-prefs`, `wave-8-phase-4-welcome-themes-host-and-dialogs`, `wave-8-phase-5-e2e-verification-and-tui-polish`.
