# tui-visual-color-picker Specification

## Purpose

Defines the pure color math, lossless RGB/HSL shadow conversion, WCAG 2.1 contrast calculation, capability-aware downsampling diagnostics, and 3-tab `ColorPickerState` navigation model powering the workbench's Visual Color Picker modal.

## Requirements

### Requirement: Lossless RGB shadow, HSL stepping, and quick-hex parsing
The color picker state model SHALL preserve exact canonical `(r, g, b)` bytes when opening an existing `ColorSpec::Rgb` until Hue, Saturation, or Lightness is explicitly modified, step Hue by `±5°` and Saturation/Lightness by `±5%` by default (`±1°`/`±1%` fine when `fine == true`), and parse `#RRGGBB` / `RRGGBB` quick-hex inputs while surfacing inline validation errors on malformed input without mutating the staged color.

#### Scenario: Preserving exact RGB bytes and stepping HSL with coarse versus fine precision
- **WHEN** `ColorPickerState` opens on `#89b4fa`, reads `staged_color()`, then steps Saturation/Lightness/Hue with `fine = false` versus `fine = true`, and finally submits valid `#a6e3a1` versus invalid `#xyz` via quick-hex capture
- **THEN** reopening `#89b4fa` returns exact `Rgb { r: 137, g: 180, b: 250 }` before any H/S/L mutation, default steps adjust by 5 units while fine steps adjust by 1 unit with proper clamping/wrapping, valid hex updates `staged_color()` with cleared error, and invalid hex retains the prior staged color while populating an inline error

### Requirement: WCAG 2.1 contrast calculation and cascaded reference color resolution
The color picker math engine SHALL compute WCAG 2.1 relative luminance and contrast ratios (`1.0` to `21.0`) with grades (`AAA` `>= 7.0`, `AA` `>= 4.5`, `LG` `>= 3.0`, `LOW` `< 3.0`), resolving the opposite reference color by cascading `widget -> globals -> active theme palette -> assumed dark #1e1e2e` (or `#cdd6f4` light when editing a background slot) along with a descriptive source label.

#### Scenario: Evaluating contrast across explicit, theme-palette, and assumed dark/light baselines
- **WHEN** `evaluate_contrast` runs for foreground and background slots with an explicit opposite color, with only an active theme palette color, and with completely transparent (`None`) backgrounds/foregrounds
- **THEN** exact WCAG 2.1 ratios and grades are produced (including `21.0:1 AAA` for black on white) and the source label accurately reports `vs bg`/`vs fg`, `vs theme`, `vs ~dark`, or `vs ~light`

### Requirement: Three-tab picker state, 6x36 xterm-256 bijection, and capability-aware downsampling
`ColorPickerState` SHALL manage `Swatches` (Active Theme Palette, Basic 16 ANSI, Curated Quick Accents), `Grid256` (System `0..=15`, `6×36` cube `16..=231`, Grayscale `232..=255` with exact 2D coordinate/index bijection), and `Truecolor` tabs, defaulting `Basic16`/`None` color levels to `Swatches` while reporting exact `downsample_color` readouts when browsing higher-depth colors.

#### Scenario: Verifying 6x36 cube bijection, 2D cursor navigation, and Basic16/None downsampling readouts
- **WHEN** `grid256_index` and `grid256_coords` are evaluated across all `0..=255` indices and `ColorPickerState` opens under `ResolvedColorLevel::Basic16`, `Ansi256`, `Truecolor`, and `None`
- **THEN** every xterm-256 index round-trips bijectively between 2D grid coordinates and index `0..=255`, `Basic16`/`None` default the initial tab to `Swatches`, and `downsampling_notice` reports the `downsample_color` target on `Basic16` and `NO_COLOR active` on `None`
