# Tasks

## 1. Pure Color Math & WCAG Contrast Engine

- [x] 1.1 Create `src/tui/color_picker.rs` and implement pure color math and contrast helpers: `basic_color_to_rgb`, `color_spec_to_rgb` (reusing `render::color::ansi256_to_rgb`), `rgb_to_hsl` / `hsl_to_rgb`, WCAG 2.1 `relative_luminance`, `contrast_ratio`, `ContrastGrade`, `ContrastSource`, `ContrastReadout`, `resolve_reference_color`, `evaluate_contrast`, `parse_quick_hex`, `format_color_spec_label`, and `downsampling_notice`.

## 2. Three-Tab Picker State Machine & Module Export

- [x] 2.1 Implement `ColorPickerTab`, `ColorPickerTarget`, `SwatchItem` / `SwatchGroup` (Active Theme Palette, Basic 16 Standard/Bright, Curated Quick Accents), `Grid256Row` with exact `6×36` cube coordinate/index bijection (`0..=255`), `TruecolorFocus`, and `ColorPickerState` (canonical `truecolor_rgb` shadow + `hsl_dirty`, `open(...)` with `ResolvedColorLevel`-aware initial tab, 2D Swatches & Grid256 navigation, `±5°`/`±5%` default and `±1°`/`±1%` fine Truecolor stepping, and global `#` quick-hex capture/validation) and export `pub mod color_picker;` + key re-exports in `src/tui/mod.rs`.

## 3. Unit Tests & Quality Checks

- [x] 3.1 Add comprehensive unit tests in `src/tui/color_picker.rs` covering lossless RGB shadow round-tripping (`#89b4fa`), HSL stepping/wrapping/clamping, WCAG 2.1 contrast ratios and baseline cascade labels, `6×36` xterm-256 index/coordinate bijection across all `0..=255` entries, `#RRGGBB` parsing & error preservation, and `Basic16`/`Ansi256`/`Truecolor`/`None` initial tab + downsampling readouts; verify `cargo test --lib tui::color_picker` and `cargo clippy --all-targets -- -D warnings` pass cleanly.
