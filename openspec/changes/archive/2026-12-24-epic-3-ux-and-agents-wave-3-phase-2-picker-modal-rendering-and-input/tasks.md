# Tasks

## 1. Option A Rounded Modal Renderer & Hit-Testing

- [x] 1.1 Add modal hit-rect tracking, adaptive framing (`compute_picker_modal_rect`: inside `middle_area` when `middle_area.height >= 12` keeping `[4]` visible, full frame below 12 rows down to `40x12`), and `render_color_picker_modal` in `src/tui/color_picker.rs` covering soft pill tabs (`Swatches`, `256 Grid`, `Truecolor`), `( × Close )`, clickable `Swatches` groups, responsive `6×36` xterm-256 matrix (2-cell `>= 78` inner cols, 1-cell `< 78`), `Truecolor` 2D half-block `▀` S×L canvas + Hue slider + H/S/L & R/G/B readouts, and persistent footer (live swatch, WCAG contrast badge with source label, `Basic16`/`None` downsampling notice, `#` quick-hex capture/error, and `( ✓ Apply )`, `( ○ Inherit )`, `( × Cancel )` soft pills).

## 2. Live Preview Staging, Undo Integration & Modal Input Trapping

- [x] 2.1 Add `pub staged_preview: Option<Config>` on `ColorPickerState` and `pub color_picker: ColorPickerState` on `WorkbenchApp` (`src/tui/app.rs`, `src/tui/mod.rs`), implementing `open_color_picker`, `refresh_color_picker_preview`, `effective_preview_config` live override, `apply_color_picker` / `inherit_color_picker` single-undo commits, `cancel_color_picker` clean revert, and `color_picker_reference_colors` for WCAG contrast.
- [x] 2.2 Render `render_color_picker_modal` in `src/tui/chrome.rs` (above `settings`/`welcome`, below `dialogs`) and implement full modal keyboard, mouse, and scroll trapping in `src/tui/input.rs` (`Tab`/`BackTab`/`1`–`3` tabs, 2D arrow/`hjkl` navigation, `Shift`/uppercase fine HSL steps, `#` global quick-hex capture suppressing global hotkeys, `Enter`/click `( ✓ Apply )`, click `( ○ Inherit )`, `Esc`/click `( × Cancel )`/`( × Close )`, and direct mouse clicks on Swatches, 256 Grid cells, S×L canvas, and Hue slider).

## 3. Unit & Headless Rendering Tests

- [x] 3.1 Add unit and headless `TestBackend` tests in `src/tui/color_picker.rs`, `src/tui/chrome.rs`, and `src/tui/input.rs` verifying all 3 tabs, clickable hit rects, `#` quick-hex capture & invalid hex preservation, live `[4]` preview without dirtying config on `Esc`, single-undo commit on `Enter`/`Inherit`, `Basic16`/`None` downsampling notice, and zero-overlap rendering across `160x45`, `120x35`, `80x24`, `60x20`, and `40x12`; confirm `cargo test` and `cargo clippy --all-targets -- -D warnings` pass cleanly.
