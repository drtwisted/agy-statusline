# Proposal

## Why

With tight rounded-cap pill and right-capped row primitives ready in `src/tui/style.rs`, the workbench chrome bars, preview toolbar, Widget Gallery, Visual Color Picker, and Themes browser must be updated so every active selector, toolbar button, swatch chip, header badge, and Themes list selection uses tight `U+E0B6`/`U+E0B4` caps with exact mouse hit-rect alignment across all viewports.

## What Changes

- **Top navigation strip & layout (`src/tui/layout.rs`, `src/tui/chrome.rs`):**
  - Drop dummy outer spaces on inactive top tabs now that tight capped active tabs match `label + 2` width; enable tight caps on the `1` focus pill, active navigation tabs, active `Settings` pill (when Settings is open), and overflow `ACTIVE`/`SWAP`/`PLACE`/`PREVIEW` badges.
- **Preview dock toolbar & Window Title strip (`src/tui/layout.rs`, `src/tui/chrome.rs`):**
  - Update full `Mock` selector to fixed 22 cols: `"Mock: "` (6) + `"‹"` (1) + tight-capped 14-col centered badge (`U+E0B6` + 12-col centered scenario name + `U+E0B4`) + `"›"` (1); update compact `Mock` badge similarly when `badge_w >= 4`.
  - Switch `Title Ref` / `Bar Ref` toggle (`ref_toggle_rect`) to tight `soft_pill_spans` (omitting caps only on ultra-narrow 2-col `●R`/`○R`).
  - Enable tight caps (`capped_if_nerd = true`) on all preview toolbar buttons (`+Line`, `-Line`, `Clone`, `Clear` and compact `+L`, `-L`, `Cl`, `X`) and Window Title strip widget chips / `PLACE @ N` badges.
- **Widget Gallery (`src/tui/gallery.rs`):**
  - Enable tight caps on the active category filter tab (`All`, `Agent`, ...) and on the `ACTIVE` tile border badge, keeping `category_rects` aligned.
- **Visual Color Picker (`src/tui/color_picker.rs`):**
  - Enable tight caps on the active tab pill (`Swatches`, `256 Grid`, `Truecolor`) and on ALL swatch chips (both active `Cyan` and unselected `DarkGray`) in `Swatches` tab, keeping `tab_rects` and `swatch_rects` aligned.
- **Themes browser (`src/tui/themes.rs`):**
  - Enable tight caps on active kind filter tabs (`All`, `Layout`, `Color`, `Compound`) and active apply scope pills (`Both`, `Status Line`, `Window Title`), and migrate selected preset rows to `selected_row_line` (adding right-side `U+E0B4` cap and `lift_selected_row_contrast` while preserving 5-dot swatch backgrounds).
- Update and expand unit and integration tests in `src/tui/{layout,chrome,gallery,color_picker,themes}.rs`, `tests/tui_shell_and_layout.rs`, and `tests/tui_color_picker.rs` for Nerd Font ON/OFF tight-cap and hit-rect parity across `160x45`..`40x12`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tui-decluttered-chrome-and-theme-browser`: Apply tight rounded caps across top strip, fixed 22-col `Mock`, `Ref` switch, preview toolbar buttons, and Themes tabs/scope + right-capped preset rows.
- `tui-visual-color-picker`: Apply tight rounded caps to active Color Picker tab pill and all swatch chips with aligned hit rects.

## Impact

- Parent Wave: `openspec/changes/epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights/`
- Depends on: `epic-4-rounded-pills-ux-wave-1-phase-1-pill-row-and-form-primitives`.
- Consumed by: `epic-4-rounded-pills-ux-wave-1-phase-3-form-alignment-buttons-and-e2e`.
- Concrete files: `src/tui/{layout,chrome,gallery,color_picker,themes}.rs`, `tests/tui_shell_and_layout.rs`, `tests/tui_color_picker.rs`.
- Verification: `cargo test --lib tui::`, `cargo test --test tui_shell_and_layout --test tui_color_picker`, and `cargo clippy --all-targets -- -D warnings`.
