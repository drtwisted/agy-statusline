# Proposal

## Why

The Visual Color Picker modal requires lossless RGB ↔ HSL conversion (with zero round-trip drift on existing `#RRGGBB` values), WCAG 2.1 relative luminance and contrast calculation against a cascaded reference background/foreground, and a deterministic 3-tab state machine (`Swatches`, `256 Grid`, `Truecolor`) before UI rendering and Inspector/Settings integration are wired. Isolating the math and state layer first makes all cursor navigation, hex parsing, contrast classification, and downsampling diagnostics directly unit-testable.

## What Changes

- **New `src/tui/color_picker.rs` (math & state foundation) + `src/tui/mod.rs` export:**
  - Pure RGB ↔ HSL conversion with canonical `truecolor_rgb: (u8, u8, u8)` shadow + `hsl_dirty: bool` so reopening an existing `#RRGGBB` preserves exact bytes until H/S/L is explicitly adjusted.
  - `color_spec_to_rgb(ColorSpec) -> (u8, u8, u8)` reusing `render::color::ansi256_to_rgb` and Basic 16 RGB table, WCAG 2.1 `relative_luminance`, `contrast_ratio`, grade classification (`AAA` `>= 7.0`, `AA` `>= 4.5`, `LG` `>= 3.0`, `LOW` `< 3.0`), and cascaded opposite-color resolution (`widget -> globals -> active theme palette -> #1e1e2e` dark / `#cdd6f4` light baseline with source label).
  - `ColorPickerTab` (`Swatches`, `Grid256`, `Truecolor`), `ColorPickerTarget` (Inspector `ColorSlot` & Settings `GlobalColorSlot`), `ColorPickerState` with `open(...)`, `staged_color()`, `Swatches` sections (Active Theme Palette tokens, Basic 16 Standard/Bright, Curated Quick Accents), `256 Grid` 2D navigation across System `0..=15`, `6×36` cube `16..=231`, and Grayscale `232..=255`, `Truecolor` `±5°`/`±5%` default and `Shift` `±1°`/`±1%` fine stepping, global `#` quick-hex capture/parsing with inline validation error, and `ResolvedColorLevel`-aware initial tab + `downsample_color` notice helper.
- **Unit tests (`src/tui/color_picker.rs`):**
  - Verify lossless RGB ↔ HSL shadow round-tripping, step clamping/wrapping, WCAG 2.1 contrast ratios and baseline cascade labels, `6×36` cube index/coordinate bijection, `#RRGGBB` parsing & error handling, and `Basic16`/`Ansi256`/`Truecolor`/`None` initial-tab + downsampling summaries.

## Capabilities

### New Capabilities
- `tui-visual-color-picker`: Pure color math, WCAG 2.1 contrast calculation, lossless RGB shadow state, 3-tab picker navigation model, quick-hex parser, and capability-aware downsampling helpers.

### Modified Capabilities

## Impact

- **Parent Wave:** `openspec/changes/epic-3-ux-and-agents-wave-3-visual-color-picker/`
- **Depends on:** `epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui` (archived).
- **Downstream consumers:** `epic-3-ux-and-agents-wave-3-phase-2-picker-modal-rendering-and-input` builds the Option A rounded modal renderer and live-preview input loop directly on `ColorPickerState`.
