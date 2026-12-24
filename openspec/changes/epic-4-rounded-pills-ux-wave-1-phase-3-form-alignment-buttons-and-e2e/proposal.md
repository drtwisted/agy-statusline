# Proposal

## Why

Property Inspector, Settings, Host, Welcome, and modal dialogs still render inline `Label: <control>` rows, rectangular full-width `Color::DarkGray` selection highlights, and background-filled `( Label )` selected buttons. Completing Phase 3 aligns every form view to the flush-left label / flush-right control layout with dimmed `·` leaders on unselected rows, rolls out right-capped selected rows and tight rounded-capped selected action buttons everywhere, and verifies full end-to-end visual and hit-test parity across all viewports.

## What Changes

- **Property Inspector (`src/tui/inspector.rs`):**
  - Migrate all property rows (switches, steppers, tri-state indicators, text fields, color swatch rows, and `hide_when`/multi-select checklists) to `split_form_row_line` (flush-left labels without trailing `:`, dimmed `·` leaders on unselected rows, flush-right controls & check-circles, consistent right-cap gutter under Nerd Font ON).
  - Update `format_compact_color_row` to compute `clear_offset` from the right-aligned control position so `color_clear_rects` (`( × )`) remain pixel-exact.
  - Migrate selected rows to `selected_row_line` and action rows (`+ Add to Line`, `+ Add to Title`, `+ Duplicate`, `× Remove`, `Reset label`) to `selected_action_pill_spans` (with `cap_bg = Some(Color::DarkGray)` when selected) while updating `hit_rect` bounds.
- **Settings window (`src/tui/settings.rs`):**
  - Migrate all preference/global rows (switches, steppers, separator, global color rows, v2 slots) to `split_form_row_line`, selected rows to `selected_row_line`, and action rows (`× Clear Default Separator`, `× Close`) to tight rounded-capped pills when selected; keep `color_clear_rects` and numeric stepper split-click bounds accurate.
- **Host tab (`src/tui/host_tab.rs`):**
  - Migrate form rows (`statusLine padding`, `stack_with_default`, summaries) to `split_form_row_line`, selected rows to `selected_row_line`, and hook/doctor action rows to tight rounded-capped pills when selected.
- **Welcome modal (`src/tui/welcome.rs`):**
  - Migrate `Starter Preset`, `Starter Color` (with tight rounded-capped selector pills using `cap_bg = Some(Color::DarkGray)` when selected), `Nerd Font`, switches, and hook switches to `split_form_row_line`, selected rows to `selected_row_line`, and `✓ Start Editing` to a tight rounded-capped pill when selected.
- **Modal dialogs (`src/tui/dialogs.rs`):**
  - Update `render_action_buttons_row` (`QuitGuard`, `CorruptOverwrite`, `HostForceOverwrite`), `ImportExport` (`Mode` & `Import Mode` tight-capped active selectors with nested `cap_bg`, split-edge form rows, right-capped selected rows, selected `Export`/`Import`/`Cancel` and safety confirm buttons), and `Help` (`× Close` selected button) to use `action_button_slot_spans` / `selected_action_pill_spans` with fixed `len + 4` horizontal slots in button rows.
- **Integration & E2E verification (`tests/tui_*.rs`):**
  - Update and expand `tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_settings_window.rs`, `tests/tui_welcome_themes_host_dialogs.rs`, and `tests/tui_e2e_workbench.rs` verifying tight rounded caps, right-capped selected rows, flush-left/flush-right alignment with dimmed `·` leaders (hidden on selected rows), selected rounded-capped buttons, hit-rect accuracy, and zero overlap across `160x45`, `120x35`, `80x24`, `60x20`, and `40x12` under both `NerdFontMode::On` and `NerdFontMode::Off`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tui-rounded-design-system`: Complete rollout and end-to-end verification of split-edge form rows, dimmed `·` leaders, flush-right checklists, right-capped selected rows, and tight rounded-capped selected action buttons across Inspector, Settings, Host, Welcome, and Dialogs.

## Impact

- Parent Wave: `openspec/changes/epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights/`
- Depends on: `epic-4-rounded-pills-ux-wave-1-phase-1-pill-row-and-form-primitives` and `epic-4-rounded-pills-ux-wave-1-phase-2-bars-gallery-themes-and-picker-caps`.
- Consumed by: `epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines` (Wave 2 codifies the verified shipped design system).
- Concrete files: `src/tui/{inspector,settings,host_tab,welcome,dialogs}.rs`, `tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_settings_window.rs`, `tests/tui_welcome_themes_host_dialogs.rs`, `tests/tui_e2e_workbench.rs`.
- Verification: `cargo test` and `cargo clippy --all-targets -- -D warnings`.
