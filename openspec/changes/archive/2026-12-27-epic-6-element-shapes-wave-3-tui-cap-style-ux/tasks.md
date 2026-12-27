# Tasks

## 1. Wave 3 Phase Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 3 phase handoffs (`epic-6-element-shapes-wave-3-phase-1-settings-shape-controls-and-picker-modal`, `epic-6-element-shapes-wave-3-phase-2-symbol-picker-apply-mode-and-themes-surface`, and `epic-6-element-shapes-wave-3-phase-3-tui-cap-style-e2e-and-parity`) via `openspec new change` and verify all three appear in `openspec list`.

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Execute `epic-6-element-shapes-wave-3-phase-1-settings-shape-controls-and-picker-modal` (Settings `Element Shape`, `Capsule Fill`, `Cap Join` rows, Option A rounded `src/tui/shape_picker.rs` modal with live staged preview, `Keep Spacing`, single-undo commit, and `Powerline (E8)` removal from Settings) and verify `cargo test --lib tui::settings`, `cargo test --lib tui::shape_picker`, `cargo test --lib tui::app`, and `cargo clippy --all-targets -- -D warnings`.
- [x] 2.2 Execute `epic-6-element-shapes-wave-3-phase-2-symbol-picker-apply-mode-and-themes-surface` (`SymbolPicker` `GlobalCap` `Apply Mode` pill toggle `This Edge | Mirror Pair | Cutout Both | Chained` with live preview and single undo, `Powerline (E8)` removal from Inspector, and `Themes` detail pane `Surface` / `Surface Alt` swatches) and verify `cargo test --lib tui::symbol_picker`, `cargo test --lib tui::inspector`, `cargo test --lib tui::themes`, and `cargo clippy --all-targets -- -D warnings`.
- [x] 2.3 Execute `epic-6-element-shapes-wave-3-phase-3-tui-cap-style-e2e-and-parity` (headless Ratatui `TestBackend` E2E suite `tests/tui_cap_style.rs` across all 9 canonical sizes `(160, 45)`..`(40, 12)` under `NerdFontMode::On` and `Off`, verifying zero square-bracket chrome, zero BMP PUA when Off, mouse hit-rect alignment, live staged preview, single-undo commits, and full suite green) and verify `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate --specs --strict --report findings`.

## Workflow follow-up

- Execute generated Tier 3 phase handoffs (`epic-6-element-shapes-wave-3-phase-1..3-*`) sequentially via `apply-wave`.
- Once all Wave 3 phases complete (`2.1` through `2.3` checked), validate `epic-6-element-shapes-wave-3-tui-cap-style-ux --strict`, sync Wave 3 specs (`tui-cap-style-selector`, `tui-settings-window`, `tui-symbol-picker-and-preview-modes`, `tui-decluttered-chrome-and-theme-browser`), archive `epic-6-element-shapes-wave-3-tui-cap-style-ux`, and run `decisions.py sync --change epic-6-element-shapes-wave-3-tui-cap-style-ux`.
