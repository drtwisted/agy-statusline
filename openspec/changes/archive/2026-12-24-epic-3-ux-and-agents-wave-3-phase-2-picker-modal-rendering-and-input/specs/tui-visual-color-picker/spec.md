# Spec Delta

## ADDED Requirements

### Requirement: Option A rounded 3-tab Visual Color Picker modal rendering and hit-testing
The workbench SHALL render an open `ColorPickerState` as a `BorderType::Rounded` (`╭─╮╰─╯`) modal anchored inside `middle_area` whenever `middle_area.height >= 12` (expanding across the full frame below `12` rows down to `40x12`), featuring clickable soft pill tabs (`Swatches`, `256 Grid`, `Truecolor`), `( × Close )`, interactive 2D bodies (Swatches, `6×36` xterm-256 matrix, half-block `▀` S×L canvas + Hue bar), and a persistent WCAG/downsampling/quick-hex/action footer.

#### Scenario: Rendering all three Visual Color Picker tabs and responsive framing across viewports
- **WHEN** `render_chrome` renders an open `ColorPickerState` across `Swatches`, `256 Grid`, and `Truecolor` tabs at `160x45`, `120x35`, `80x24`, `60x20`, and `40x12`
- **THEN** the modal frame uses rounded corners, `middle_area.height >= 12` keeps `[4] Live Preview` uncovered below the modal, `40x12` expands cleanly with compact tab labels and zero panic or overlap, `256 Grid` uses 2-cell swatches at `>= 78` inner cols and 1-cell swatches below `78`, and every clickable tab, swatch, grid cell, canvas/hue rect, and footer pill aligns with rendered cells

### Requirement: Non-destructive live preview staging, single-undo commit, and modal input trapping
While the Visual Color Picker modal is open, `WorkbenchApp` SHALL trap all keyboard, mouse, and scroll events inside the modal, preview every staged color change live on `[4] Live Preview` via `effective_preview_config` without mutating `app.config`, dirty state, or undo history, commit `( ✓ Apply )` / `Enter` or `( ○ Inherit )` as a single undoable edit, revert cleanly on `Esc` / `( × Cancel )` / `( × Close )`, and suppress global hotkeys while `#` quick-hex capture is active.

#### Scenario: Live-previewing, quick-hex editing, cancelling, and applying with single-undo integrity
- **WHEN** the user opens the Color Picker modal, navigates across tabs or clicks cells, presses `#` to type `#a6e3a1` (or invalid `#zzz`), and either cancels with `Esc` or confirms with `Enter`
- **THEN** `[4] Live Preview` reflects every staged color immediately while `app.config` stays unmodified, invalid `#zzz` shows an inline error without closing the modal, `Esc` restores the prior preview with zero undo entries added, and `Enter` applies the staged color in a single undoable mutation (`Ctrl+Z` restores the original color cleanly)
