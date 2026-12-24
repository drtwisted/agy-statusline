# Tasks

## 1. Collapse Inspector & Settings Color Controls into Single Swatch Rows

- [x] 1.1 Replace `InspectorRow::{ColorMode, ColorValue, ColorClear}` in `src/tui/inspector.rs` with a single compact rounded swatch row `InspectorRow::ColorRow { slot: ColorSlot, label: String }` (`<Label>  ● <value>  ( Pick )  ( × )`), wire `Enter`/`Space`/click to `app.open_color_picker(...)` and `Backspace`/`Delete`/click-`( × )` to direct undoable clear, and remove dead `ColorPickerMode` / `TextCapture::InspectorHexColor` plumbing from `inspector.rs`, `app.rs`, and `mod.rs`.
- [x] 1.2 Replace `SettingsRow::{GlobalColorMode, GlobalColorValue, GlobalColorClear}` in `src/tui/settings.rs` with single compact rounded swatch rows `SettingsRow::GlobalColorRow { slot: GlobalColorSlot }` (`Global Foreground`, `Global Background`), wire `Enter`/`Space`/click to open the shared Visual Color Picker on top of Settings and `Backspace`/`Delete`/click-`( × )` to direct undoable clear, and update `src/tui/input.rs` (`Backspace`/`Delete` direct clear and removal of dead `SettingsHexColor` / `GlobalColorMode` branches).

## 2. Full Integration, E2E & Multi-Viewport Verification

- [x] 2.1 Update unit, integration, and E2E tests (`src/tui/inspector.rs`, `src/tui/settings.rs`, `tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_settings_window.rs`, `tests/tui_e2e_workbench.rs`) to use the single-row swatch + Visual Color Picker modal workflow and add thorough headless `TestBackend` E2E coverage across `Swatches`, `256 Grid`, `Truecolor` HSL + `#` quick-hex + invalid hex error, live `[4]` preview, `Esc` revert, `Enter` single-undo apply, direct `×`/`Backspace` clear, `Basic16`/`None` downsampling readout, and `40x12`, `60x20`, `80x24`, `120x35`, `160x45` viewports.
- [x] 2.2 Run `cargo test` and `cargo clippy --all-targets -- -D warnings` and confirm every test passes with zero warnings.
