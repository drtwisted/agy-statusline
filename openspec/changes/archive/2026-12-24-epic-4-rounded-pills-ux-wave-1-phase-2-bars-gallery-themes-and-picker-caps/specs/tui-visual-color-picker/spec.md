# Spec Delta

## MODIFIED Requirements

### Requirement: Option A rounded 3-tab Visual Color Picker modal rendering and hit-testing
The workbench SHALL render an open `ColorPickerState` as a `BorderType::Rounded` modal anchored inside `middle_area` when `middle_area.height >= 12` (expanding across the frame down to `40x12`), with tight rounded-capped active tab pills and tight rounded-capped swatch chips (active and unselected) under Nerd Font ON, `( × Close )`, interactive 2D bodies, and a persistent WCAG/downsampling/hex/action footer.

#### Scenario: Rendering all three Visual Color Picker tabs and responsive framing across viewports
- **WHEN** `render_chrome` renders an open `ColorPickerState` across `Swatches`, `256 Grid`, and `Truecolor` tabs at `160x45`, `120x35`, `80x24`, `60x20`, and `40x12` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** the modal frame uses rounded corners, `middle_area.height >= 12` keeps `4 Live Preview` uncovered below the modal, `40x12` expands cleanly with compact tab labels and zero overlap, `NerdFontMode::On` renders tight `U+E0B6`/`U+E0B4` caps with zero inner spaces on the active tab pill and every solid-fill swatch chip (active Cyan and unselected DarkGray) while `NerdFontMode::Off` renders same-width padded pills with zero BMP PUA glyphs, `256 Grid` uses 2-cell swatches at `>= 78` inner cols and 1-cell swatches below `78`, and every clickable hit rect aligns with rendered cells
