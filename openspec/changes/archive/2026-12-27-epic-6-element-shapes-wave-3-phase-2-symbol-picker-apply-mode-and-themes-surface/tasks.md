# Tasks

## 1. SymbolPicker Apply Mode, Inspector Cleanup, and Themes Surface Swatches

- [x] 1.1 Add `SymbolApplyMode` (`ThisEdge`, `MirrorPair`, `CutoutBoth`, `Chained`), `apply_global_cap_with_mode`, compact Option A pill rendering (`apply_mode_rects` with narrow fallback labels and zero BMP PUA when Off) in `src/tui/symbol_picker.rs` (re-exporting from `src/tui/mod.rs`), and wire live staged preview (`effective_preview_config()`), single-undo `commit_symbol_picker()`, `m` hotkey, and click hit testing across `src/tui/app.rs` and `src/tui/input.rs`, with unit tests (`cargo test --lib -- tui::symbol_picker tui::app tui::input`).
- [x] 1.2 Remove the superseded `Powerline (E8)` read-only placeholder row from `src/tui/inspector.rs` (preserving `Gradient (E4)` and `Custom Command (D4)`), updating any unit or integration tests referencing Inspector `Powerline (E8)` (`cargo test --lib tui::inspector`).
- [x] 1.3 Add labeled `Surface` and `Surface Alt` swatch indicators to the `Themes` detail pane in `src/tui/themes.rs` whenever the highlighted preset defines `palette.surface` or `palette.surface_alt` (preserving compact 5-dot list row swatches and PUA-free Nerd Font Off parity), with unit tests (`cargo test --lib tui::themes`).
- [x] 1.4 Run full verification (`cargo test --lib tui::style`, `cargo test --lib tui::icons`, `cargo test`, `cargo clippy --all-targets -- -D warnings`) and confirm zero errors, zero warnings, and zero doc-sync drift.

## Workflow follow-up

- Run independent Step 2 verification and strict decision validation (`decisions.py validate --change epic-6-element-shapes-wave-3-phase-2-symbol-picker-apply-mode-and-themes-surface --strict`).
- Sync delta specs, archive `epic-6-element-shapes-wave-3-phase-2-symbol-picker-apply-mode-and-themes-surface`, sync decisions, and tick task `2.2` in `openspec/changes/epic-6-element-shapes-wave-3-tui-cap-style-ux/tasks.md`.
