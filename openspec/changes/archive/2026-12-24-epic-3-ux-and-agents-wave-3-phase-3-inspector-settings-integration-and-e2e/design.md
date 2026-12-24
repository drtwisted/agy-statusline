# Design

## Context

Phases 1 and 2 delivered the pure color math, WCAG 2.1 contrast engine, 3-tab `ColorPickerState`, Option A rounded modal renderer, live preview staging via `effective_preview_config()`, single-undo commit/revert, and modal input trapping in `src/tui/{color_picker,app,chrome,input,mod}.rs`.

Phase 3 completes Wave 3 by collapsing the legacy 3-row color steppers in Property Inspector (`src/tui/inspector.rs`) and Settings (`src/tui/settings.rs`) into single compact rounded swatch rows wired to `app.open_color_picker(...)`, adding direct `Backspace`/`Delete`/click-`( × )` clear, removing dead inline hex-capture / `ColorPickerMode` code, and verifying all flows end-to-end across `40x12`..`160x45` and all color levels.

## Goals / Non-Goals

**Goals:**
- Replace `InspectorRow::{ColorMode, ColorValue, ColorClear}` with `InspectorRow::ColorRow { slot: ColorSlot, label: String }`.
- Replace `SettingsRow::{GlobalColorMode, GlobalColorValue, GlobalColorClear}` with `SettingsRow::GlobalColorRow { slot: GlobalColorSlot }`.
- Render each compact row as `<prefix><Label>  ● <value>  ( Pick )  ( × )` (omitting or dimming `( × )` when already `Inherit`, and tracking separate `clear_rect` hits so clicking `( × )` clears directly while clicking the row or `( Pick )` opens the Visual Color Picker modal).
- Support keyboard `Enter`/`Space` to open the picker and `Backspace`/`Delete` to clear directly to `None` via an undoable mutation.
- Update all unit, integration, and E2E tests without weakening any behavioral assertions (16-color, 256-color, truecolor `#RRGGBB`, invalid hex error, clear to `None`, undo/redo, narrow breakpoints).

**Non-Goals:**
- Altering `ColorSpec` JSON schema or v2 Gradient (`E4`) placeholder rows.

## Implementation Details

### 1. Property Inspector (`src/tui/inspector.rs`)
- Replace `ColorMode` / `ColorValue` / `ColorClear` enum variants with `InspectorRow::ColorRow { slot: ColorSlot, label: String }`.
- Emit one `ColorRow` for `fg` (`"Foreground"`), one for `bg` (`"Background"`), and one for each `OptionKind::Color` descriptor (`desc.display_name`).
- Store `pub color_clear_rects: Vec<(usize, Rect)>` on `InspectorState` alongside `row_rects` so mouse clicks on `( × )` invoke direct clear (`mutate_inspected_widget` setting slot to `None`) whereas clicks elsewhere on the row (including `( Pick )`) open `app.open_color_picker(ColorPickerTarget::Inspector { slot, title }, current)`.
- On `Enter`/`Space` (via `activate_inspector_row` or `input.rs`), open `app.open_color_picker(...)`; on `Backspace`/`Delete` while a `ColorRow` is selected, clear the slot to `None` via an undoable mutation (no-op if already `None`).
- Remove unused `ColorPickerMode`, `InspectorState.color_mode`, `InspectorState.hex_error`, and `TextCapture::InspectorHexColor` (keeping `parse_hex_color` only if referenced by external tests or delegating cleanly).

### 2. Settings Window (`src/tui/settings.rs`, `src/tui/app.rs`, `src/tui/input.rs`)
- Replace `GlobalColorMode` / `GlobalColorValue` / `GlobalColorClear` with `SettingsRow::GlobalColorRow { slot: GlobalColorSlot }` (2 rows total: `Global Foreground` and `Global Background`).
- Store `pub color_clear_rects: Vec<(GlobalColorSlot, Rect)>` on `SettingsState` so clicking `( × )` clears `config.globals.fg` or `bg` to `None` with undo, and clicking the row / `( Pick )` or pressing `Enter`/`Space` opens `app.open_color_picker(ColorPickerTarget::Settings { slot, title }, current)` on top of the open Settings modal.
- Handle `Backspace`/`Delete` on a selected `GlobalColorRow` in `src/tui/input.rs` to clear the global color slot directly via an undoable edit.
- Remove dead `SettingsState.color_mode`, `SettingsState.hex_error`, and `TextCapture::SettingsHexColor` branches cleanly.

### 3. Integration & E2E Tests (`tests/tui_*.rs`)
- Update `tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_settings_window.rs`, and `tests/tui_e2e_workbench.rs` to exercise the single-row swatch controls + 3-tab Visual Color Picker modal (`Swatches`, `256 Grid`, `Truecolor` + `#` quick-hex + invalid hex error + `Esc` revert + `Enter` single-undo apply + direct `Backspace`/click-`( × )` clear + `Basic16`/`None` downsampling readout + `40x12`..`160x45` zero-overlap).
