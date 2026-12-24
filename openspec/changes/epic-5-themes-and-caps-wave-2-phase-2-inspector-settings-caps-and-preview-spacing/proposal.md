# Proposal

## Why

With the reusable Symbol Picker modal built in Phase 1 and cap/center-mode rendering built in Wave 1, Property Inspector and Settings need to wire every symbol field to the Symbol Picker, expose Wave 1's cap/separator/cap-color/`center_mode` controls, and add clean borderless breathing room around the Property Inspector's top widget live preview.

## What Changes

- Wire the Option A rounded Symbol Picker modal into Property Inspector (`OptionGlyph` rows including `icon`, `custom_symbol`, `separator`, plus new Common Styling per-widget `start_cap`, `end_cap`, and `separator` override rows) and Settings (`default_separator`, plus new global `start_cap` and `end_cap` rows).
- Add per-widget `start_cap_fg` / `end_cap_fg` compact Color Picker rows in Inspector and global `center_mode` (`Off | Literal | Mirror`) stepper + global `start_cap_fg` / `end_cap_fg` compact Color Picker rows in Settings, reusing `split_form_row_line`, `format_compact_color_row`, `selected_row_line`, and `lift_selected_row_contrast` with zero square-bracket chrome.
- Redesign `render_inspector_preview` in `src/tui/inspector.rs` to provide a borderless clean margin (1 blank row above, 1 blank row below, 2-column horizontal inset) around the widget live preview, collapsing cleanly below 10 rows down to `40x12` and rendering against `effective_preview_config`.
- Add unit and headless Ratatui `TestBackend` tests across `160x45`..`40x12` verifying Inspector preview spacing, Symbol Picker and Color Picker wiring, Settings cap/`center_mode` edits with undo/redo, mouse hit-rect alignment, and Nerd Font On vs Off PUA-free parity.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tui-gallery-inspector-and-interaction`: Wire Symbol Picker into glyph/cap/separator rows, add per-widget cap/separator/cap-color rows, and add borderless clean margin around Inspector widget preview.
- `tui-settings-window`: Wire Symbol Picker into `default_separator`/global caps, add global `center_mode` stepper and cap color picker rows.
- `tui-symbol-picker-and-preview-modes`: Add borderless clean margin around Property Inspector widget live preview.

## Impact

- Parent wave: `openspec/changes/epic-5-themes-and-caps-wave-2-pickers-and-preview-ux/`
- Depends on: `epic-5-themes-and-caps-wave-2-phase-1-symbol-picker-modal`, Wave 2 D-002
- Consumed by: `epic-5-themes-and-caps-wave-2-phase-3-live-preview-edit-and-in-use-modes`, Wave 3
- **TUI Parity Impact:** Affects Nerd Font ON/OFF parity (zero `U+E000..=U+F8FF` when Off), Inspector and Settings row/clear mouse hit rects, and narrow widths (`160x45`..`40x12` preview margin compaction).
- Target files: `src/tui/inspector.rs`, `src/tui/settings.rs`, `src/tui/app.rs`, `src/tui/input.rs`, `tests/tui_*.rs`.
- Verification: `cargo test --lib tui::`, `cargo test`, `cargo clippy --all-targets -- -D warnings`.
