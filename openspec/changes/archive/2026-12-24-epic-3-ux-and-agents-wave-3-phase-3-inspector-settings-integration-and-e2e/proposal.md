# Proposal

## Why

With the shared 3-tab Visual Color Picker modal implemented and wired into live preview and modal input handling (Phase 2), the Property Inspector and Settings window still render 3-row linear color steppers (`ColorMode`, `ColorValue`, `ColorClear` and `GlobalColorMode`, `GlobalColorValue`, `GlobalColorClear`). Collapsing them into single compact rounded swatch rows completes the Wave 3 UX and enables full end-to-end verification across all viewports and color levels.

## What Changes

- **`src/tui/inspector.rs`:**
  - Replace the 3-row `ColorMode` / `ColorValue` / `ColorClear` variants for `fg`, `bg`, and `OptionKind::Color` with a single compact rounded swatch row (`ColorRow { slot, label }`): `<Label>   ● <value>   ( Pick )   ( × )` (using live swatch color + `Inherit` when `None`).
  - Pressing `Enter`/`Space` or clicking the row/`( Pick )` opens `WorkbenchApp.color_picker` targeted at that slot; pressing `Backspace`/`Delete` or clicking `( × )` clears the color slot directly to `None` via an undoable mutation.
- **`src/tui/settings.rs` & `src/tui/input.rs`:**
  - Replace `GlobalColorMode` / `GlobalColorValue` / `GlobalColorClear` with single compact rounded swatch rows (`GlobalColorRow { slot }`) for `Global Foreground` and `Global Background`, opening the shared Visual Color Picker on top of Settings (returning cleanly to Settings when closed) and supporting direct `Backspace`/`Delete`/click-`( × )` clear with undo/redo.
  - Remove dead inline color-hex text capture branches replaced by the picker's `#` quick-hex mode.
- **Integration & E2E Tests (`tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_settings_window.rs`, `tests/tui_e2e_workbench.rs`):**
  - Migrate existing Inspector and Settings color assertions to the single-row swatch + Visual Color Picker workflow without weakening any behavioral coverage (Basic 16, ANSI 256, Truecolor `#RRGGBB`, invalid hex error, clear to `None`, undo/redo).
  - Add comprehensive headless `TestBackend` E2E tests covering opening from Inspector & Settings, live preview updates on `[4]`, `Swatches` theme palette selection, `256 Grid` 2D click, `Truecolor` HSL + `#` quick-hex, `Esc` revert, `Enter` single-undo apply, direct `×`/`Backspace` clear, `Basic16`/`None` downsampling readout, and zero-overlap rendering across `40x12`, `60x20`, `80x24`, `120x35`, and `160x45`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tui-gallery-inspector-and-interaction`: Replace 3-row Inspector color steppers with single compact rounded swatch rows opening the Visual Color Picker or clearing directly.
- `tui-settings-window`: Replace 3-row Settings global color steppers with single compact rounded swatch rows opening the Visual Color Picker or clearing directly.
- `tui-visual-color-picker`: Complete end-to-end integration and multi-viewport verification from both Property Inspector and Settings entry points.

## Impact

- **Parent Wave:** `openspec/changes/epic-3-ux-and-agents-wave-3-visual-color-picker/`
- **Depends on:** `epic-3-ux-and-agents-wave-3-phase-2-picker-modal-rendering-and-input`.
- **Downstream consumers:** Final Wave 3 archival and completion of `epic-3-ux-and-agents`.
