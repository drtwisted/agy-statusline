# Spec Delta

## Purpose

Defines the shared 3-tab rounded Visual Color Picker modal (`Swatches`, `256 Grid`, and `Truecolor` HSL/Hex) for `agy-statusline`'s interactive workbench TUI, featuring live statusline preview, lossless RGB shadow round-tripping, WCAG contrast guidance, global `#` quick-hex jump, capability-aware downsampling notices, and responsive framing down to `40x12`.

## ADDED Requirements

### Requirement: Shared 3-tab rounded Visual Color Picker modal with live preview and undoable commit
The workbench SHALL provide a shared `BorderType::Rounded` Visual Color Picker modal with three tabs (`Swatches`, `256 Grid`, `Truecolor`) opened from any Inspector or Settings color slot. Navigating inside the modal SHALL preview the staged color live on `[4] Live Preview` without mutating undo history, confirming `( ✓ Apply )` / `Enter` or `( ○ Inherit )` SHALL commit a single undoable edit, and `Esc` / `( × Cancel )` SHALL revert cleanly.

#### Scenario: Live-previewing, applying, inheriting, and cancelling colors from the modal
- **WHEN** the user opens the Visual Color Picker for a foreground or background color slot, navigates across `Swatches`, `256 Grid`, or `Truecolor`, and either confirms with `Enter` / `( ✓ Apply )`, selects `( ○ Inherit )`, or cancels with `Esc` / `( × Cancel )`
- **THEN** `[4] Live Preview` reflects every staged color change immediately while open, `Enter` commits one undoable config mutation, `( ○ Inherit )` clears the slot to `None` with undo, and `Esc` restores the original color without creating an undo entry or dirtying clean state

### Requirement: Swatches tab with active theme palette, Basic 16 ANSI, and curated quick accents
The `Swatches` tab SHALL present clickable rounded swatch chips grouped into Active Theme Palette tokens (when the active theme defines palette colors), Basic 16 ANSI colors (Standard 0–7 and Bright 8–15), and curated quick accents, supporting 2D arrow/`hjkl` and single-click selection.

#### Scenario: Selecting active theme palette and Basic 16 swatches
- **WHEN** the user opens the Color Picker on the `Swatches` tab while a color theme is active and selects a theme palette token or Basic 16 swatch via keyboard or mouse click
- **THEN** the staged color updates immediately to the chosen `ColorSpec`, `[4] Live Preview` updates live, and the modal footer displays the matching swatch and readout

### Requirement: Responsive 2D xterm-256 Grid tab (System 0–15, 6x36 cube, Grayscale 232–255)
The `256 Grid` tab SHALL render System 0–15, the 6×6×6 color cube (`16..=231`) arranged as 6 rows × 36 columns (2-cell wide swatches at inner width `>= 78`, compacting to 1-cell swatches below `78`), and Grayscale `232..=255`, with full 2D arrow/`hjkl` and single-click hit-target navigation.

#### Scenario: Navigating and clicking the responsive 6x36 xterm-256 cube across widths
- **WHEN** the user switches to `256 Grid` at `120x35` (`>= 78` inner cols) versus `80x24` (`< 78` inner cols) and navigates with arrow/`hjkl` keys or clicks cells across System, Cube, and Grayscale rows
- **THEN** all three sections fit without vertical scrolling at `80x24` and above, every clickable cell maps accurately to its `ColorSpec::Ansi256(idx)` value, and the staged color updates live

### Requirement: Truecolor 2D HSL spectrum, lossless RGB shadow, and global quick-hex input
The `Truecolor` tab SHALL render a 2D half-block (`▀`) Saturation × Lightness spectrum, interactive Hue slider, and H/S/L plus R/G/B readouts with `±5°`/`±5%` default steps (`Shift` for `±1°`/`±1%` fine steps), preserve canonical `(r, g, b)` without round-trip drift until H/S/L is mutated, and allow pressing `#` from any tab to enter a `#RRGGBB` hex value directly.

#### Scenario: Reopening an existing RGB hex color and using global quick-hex entry
- **WHEN** the user opens the Color Picker on `#89b4fa`, switches to `Truecolor`, presses `Shift+Right` or presses `#` from any tab to enter `#a6e3a1` (or an invalid hex string)
- **THEN** reopening `#89b4fa` preserves its exact RGB bytes before any H/S/L mutation, `Shift` adjusts by 1 unit while unshifted arrows step by 5 units, valid `#RRGGBB` updates the staged color immediately, and invalid hex shows an inline error without mutating config

### Requirement: WCAG contrast indicator, capability-aware downsampling, and adaptive framing down to 40x12
The modal footer SHALL compute WCAG 2.1 contrast against the effective opposite color (cascading `widget -> globals -> active theme palette -> #1e1e2e` dark / `#cdd6f4` light baseline with source label), default `Basic16`/`None` terminals to `Swatches` with a non-blocking `downsample_color` footer notice while keeping all tabs browsable, and anchor inside `middle_area` when `middle_area.height >= 12` (expanding to full frame below 12 rows down to `40x12`).

#### Scenario: Verifying contrast baseline, low-color notice, and narrow viewport framing
- **WHEN** the Color Picker opens on a widget with transparent background under `Basic16` versus `Truecolor`, and renders across `160x45`, `120x35`, `80x24`, `60x20`, and `40x12`
- **THEN** the footer displays the WCAG contrast ratio and source label (`vs theme` or `vs ~dark`), `Basic16` lands on `Swatches` and shows the `downsample_color` result when browsing `256 Grid`/`Truecolor`, `[4] Live Preview` stays visible whenever `middle_area.height >= 12`, and `40x12` expands cleanly with zero panic or overlap

### Requirement: Wave 3 three-phase atomic decomposition
Wave 3 SHALL decompose implementation into three sequential, independently verifiable Tier 3 phase handoffs carrying the full parent wave prefix: `epic-3-ux-and-agents-wave-3-phase-1-color-math-and-picker-state`, `epic-3-ux-and-agents-wave-3-phase-2-picker-modal-rendering-and-input`, and `epic-3-ux-and-agents-wave-3-phase-3-inspector-settings-integration-and-e2e`.

#### Scenario: Verifying Wave 3 phase handoff scaffolding
- **WHEN** Wave 3 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase changes exist under `openspec/changes/` with concrete file and verification scopes linked back to `epic-3-ux-and-agents-wave-3-visual-color-picker`
