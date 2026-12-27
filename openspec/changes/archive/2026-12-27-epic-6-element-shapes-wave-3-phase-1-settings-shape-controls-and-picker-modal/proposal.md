# Proposal

## Why

Settings currently requires editing `Start Cap`, `End Cap`, `Default Separator`, and `Padding` individually with no curated shape selector or `Capsule Fill` / `Cap Join` controls, while still displaying a stale `"Powerline (E8) — Coming in v2 (read-only)"` placeholder. Phase 1 adds Option A rounded `Element Shape`, `Capsule Fill`, and `Cap Join` controls in Settings plus a dedicated Option A Element Shape Picker modal with live staged preview and single-undo commits.

## What Changes

- **`src/tui/settings.rs`**:
  - Add `SettingsRow::GlobalCapShape` (inline `←`/`→` stepper across `builtin_cap_shapes()` + `Enter`/click opening the Element Shape Picker modal), `SettingsRow::GlobalCapsuleFill` (`‹ Auto ›` / `‹ On ›` / `‹ Off ›`), and `SettingsRow::GlobalCapJoin` (`‹ Standalone ›` / `‹ Chained ›`) above `Start Cap` / `End Cap`.
  - Remove the superseded `V2GlobalSlot { label: "Powerline (E8)", .. }` row (keeping `Gradient (E4)`).
- **`src/tui/shape_picker.rs` & `src/tui/{app,input,interaction,mod}.rs`**:
  - Create the Option A rounded Element Shape Picker modal (`ShapePickerState`, `render_shape_picker_modal`, hit rects, keyboard/mouse handlers) using `rounded_block`, `section_divider_line`, `selected_row_line` (`lift_selected_row_contrast`), `soft_pill_spans_on_bg` (`cap_bg`), `semantic_switch_spans` (`Keep Spacing`), and fixed-slot `action_button_slot_spans` (`( Apply )`, `( Cancel )`).
  - Wire live non-destructive preview through `WorkbenchApp::effective_preview_config()`, single undoable commit on `HistoryStack`, and zero BMP PUA (`U+E000..=U+F8FF`) output under `NerdFontMode::Off`.
- **Tests (`src/tui/shape_picker.rs`, `src/tui/settings.rs`, `src/tui/app.rs`)**:
  - Cover inline stepping, modal open/browse/preview/apply/undo/cancel, `Keep Spacing`, mouse hit rects, and Nerd Font On vs Off PUA-free output.

## Capabilities

### New Capabilities
- None (implements the Settings + Shape Picker modal subset of `tui-cap-style-selector`).

### Modified Capabilities
- `tui-settings-window`: Add `Element Shape`, `Capsule Fill`, and `Cap Join` rows and remove stale `Powerline (E8)` placeholder.

## Impact

- **Parent Wave**: `openspec/changes/epic-6-element-shapes-wave-3-tui-cap-style-ux/`
- **Depends on**: None (first phase of Wave 3)
- **Downstream consumers**: `epic-6-element-shapes-wave-3-phase-2-symbol-picker-apply-mode-and-themes-surface`, `epic-6-element-shapes-wave-3-phase-3-tui-cap-style-e2e-and-parity`
- **Verification**: `cargo test --lib tui::settings`, `cargo test --lib tui::shape_picker`, `cargo test --lib tui::app`, `cargo clippy --all-targets -- -D warnings`
