# Proposal

## Why

With `ColorPickerState` and pure color math in place (Phase 1), the workbench needs the interactive Option A rounded 3-tab Visual Color Picker modal rendered above `[4] Live Preview` with real-time non-destructive preview updates, single-undo commit/revert, full mouse hit-testing, and responsive framing down to `40x12`.

## What Changes

- **`src/tui/color_picker.rs` (Option A rounded modal rendering & hit-testing):**
  - Render the rounded modal (`rounded_block`) with soft pill tab strip (`Swatches`, `256 Grid`, `Truecolor`, compacting to `Swatches · 256 · RGB` on narrow viewports) and `( × Close )` pill.
  - `Swatches` tab: clickable swatch chips for Active Theme Palette, Basic 16 Standard/Bright, and Curated Quick Accents.
  - `256 Grid` tab: clickable System `0..=15`, responsive `6×36` color cube (`16..=231`, 2-cell wide at `>= 78` inner cols and 1-cell compact `< 78`), and Grayscale `232..=255` with crisp selection indicator.
  - `Truecolor` tab: 2D half-block (`▀`) Saturation × Lightness spectrum canvas, interactive Hue slider bar, H/S/L and R/G/B steppers/readouts, and clickable direct-pick hit rects.
  - Persistent footer: live swatch, hex/ANSI readout, WCAG contrast badge (`Aa X.X:1 <grade> (vs <source>)`), `Basic16`/`None` downsampling readout (`↓ Basic16: ...` / `NO_COLOR`), `#` quick-hex capture prompt + inline error, and clickable `( ✓ Apply )`, `( ○ Inherit )`, `( × Cancel )` soft pills.
  - Adaptive framing: anchor centered inside `middle_area` when `middle_area.height >= 12` (keeping `[4] Live Preview` uncovered below), expanding to full frame when `middle_area.height < 12` down to `40x12`.
- **`src/tui/app.rs`, `src/tui/chrome.rs`, `src/tui/input.rs`, `src/tui/mod.rs`:**
  - Add `pub color_picker: ColorPickerState` on `WorkbenchApp` with helpers to open, apply (single undoable mutation), inherit/clear (single undoable mutation), and cancel (clean revert).
  - Apply staged picker color inside `WorkbenchApp::effective_preview_config()` so `[4] Live Preview` updates live on every navigation step without mutating `app.config`, dirty state, or undo stack until confirmed.
  - Render `render_color_picker_modal` in `render_chrome` above `settings`/`welcome` (and below `dialogs`), and trap keyboard/mouse/scroll events in `input.rs` while open (suppressing global hotkeys during `#` quick-hex capture).
- **Unit tests (`src/tui/color_picker.rs`, `src/tui/chrome.rs`, `src/tui/input.rs`):**
  - Headless `TestBackend` verification of all 3 tabs, click hit rects, `#` quick-hex capture, live preview without dirtying config on `Esc`, single-undo commit on `Enter`, and responsive rendering across `160x45`, `120x35`, `80x24`, `60x20`, and `40x12`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tui-visual-color-picker`: Render the Option A rounded 3-tab modal with half-block HSL canvas, responsive 6×36 256-grid, persistent WCAG/downsample/action footer, live `[4]` preview staging, and modal input trapping.

## Impact

- **Parent Wave:** `openspec/changes/epic-3-ux-and-agents-wave-3-visual-color-picker/`
- **Depends on:** `epic-3-ux-and-agents-wave-3-phase-1-color-math-and-picker-state`.
- **Downstream consumers:** `epic-3-ux-and-agents-wave-3-phase-3-inspector-settings-integration-and-e2e` wires Inspector and Settings single-row swatch controls to open this modal.
