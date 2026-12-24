# Tasks

## 1. Wave 3 Phase Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 3 phase handoffs (`epic-3-ux-and-agents-wave-3-phase-1-color-math-and-picker-state`, `epic-3-ux-and-agents-wave-3-phase-2-picker-modal-rendering-and-input`, and `epic-3-ux-and-agents-wave-3-phase-3-inspector-settings-integration-and-e2e`) via `openspec new change` and verify all three appear in `openspec list`.

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Execute `epic-3-ux-and-agents-wave-3-phase-1-color-math-and-picker-state` via `apply-wave` (new `src/tui/color_picker.rs` pure RGB↔HSL lossless shadow math, WCAG 2.1 contrast & reference cascade, `ColorPickerState`, `Swatches` groups, `6×36` 256-grid cursor nav, `Truecolor` HSL/RGB/Hex state + `#` quick-hex parser, and `src/tui/mod.rs` export) and verify `cargo test --lib tui::color_picker` and `cargo clippy --all-targets -- -D warnings` pass.
- [ ] 2.2 Execute `epic-3-ux-and-agents-wave-3-phase-2-picker-modal-rendering-and-input` via `apply-wave` (Option A rounded 3-tab modal renderer with `▀` half-block S×L canvas, Hue bar, responsive `6×36` 256-grid, WCAG/downsample/action footer, adaptive `middle_area` vs full-frame framing, live-preview override via `effective_preview_config`, single-undo commit/revert, and modal input trapping in `color_picker.rs`, `app.rs`, `chrome.rs`, `input.rs`, `mod.rs`) and verify `cargo test --lib tui::color_picker`, `cargo test --lib tui::chrome`, `cargo test --lib tui::input`, and `cargo clippy --all-targets -- -D warnings` pass.
- [ ] 2.3 Execute `epic-3-ux-and-agents-wave-3-phase-3-inspector-settings-integration-and-e2e` via `apply-wave` (collapse 3-row color steppers into single compact rounded swatch rows in `inspector.rs` and `settings.rs` wired to the Visual Color Picker modal with direct `Backspace`/click-`×` clear, plus full integration/E2E tests across `40x12`..`160x45` and all color levels) and verify `cargo test` and `cargo clippy --all-targets -- -D warnings` pass.

## Workflow follow-up

- Execute each Tier 3 phase handoff (`epic-3-ux-and-agents-wave-3-phase-1..3-*`) sequentially via `apply-wave`.
- Once all Wave 3 phases finish (`2.1` through `2.3` checked), validate `epic-3-ux-and-agents-wave-3-visual-color-picker` strictly, sync specs, archive the wave, and run `decisions.py sync --change epic-3-ux-and-agents-wave-3-visual-color-picker`.
