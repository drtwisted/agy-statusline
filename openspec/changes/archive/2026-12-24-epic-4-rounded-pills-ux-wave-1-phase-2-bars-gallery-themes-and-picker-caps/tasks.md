# Tasks

## 1. Chrome, Preview Toolbar, Gallery, Color Picker, and Themes Caps

- [x] 1.1 Update `src/tui/layout.rs` and `src/tui/chrome.rs` for tight rounded caps across the top strip (`1` focus pill, open `Settings` pill, active tabs/badges), fixed 22-col `Mock` selector (`"Mock: "` + 1-col `"‹"` + 14-col tight-capped centered badge + 1-col `"›"`, plus capped compact Mock when `badge_w >= 4`), tight-capped `Ref` toggle (`Title Ref`/`Bar Ref`, uncapped only on 2-col `●R`/`○R`), tight-capped preview toolbar buttons (`+Line`/`-Line`/`Clone`/`Clear` & compact forms), and tight-capped Window Title strip solid chips and `PLACE @ N` badges; add/update unit tests in `src/tui/layout.rs` and `src/tui/chrome.rs` and verify `cargo test --lib tui::layout && cargo test --lib tui::chrome` pass.
- [x] 1.2 Update `src/tui/gallery.rs` to enable tight rounded caps on the active category filter tab (`capped_if_nerd = active`) and the `ACTIVE` tile border badge while keeping `category_rects` aligned across Nerd Font ON/OFF, add/update unit tests in `src/tui/gallery.rs`, and verify `cargo test --lib tui::gallery` passes.
- [x] 1.3 Update `src/tui/color_picker.rs` to enable tight rounded caps on the active tab pill (`capped_if_nerd = active`) and on all swatch chips (active `Cyan` and unselected `DarkGray`, width `display_width("● <short>") + 2` matching OFF mode) in `render_swatches_body` while keeping `tab_rects` and `swatch_rects` aligned, add/update unit tests in `src/tui/color_picker.rs`, and verify `cargo test --lib tui::color_picker` passes.
- [x] 1.4 Update `src/tui/themes.rs` to enable tight rounded caps on active kind filter tabs (`All`, `Layout`, `Color`, `Compound`) and active apply scope pills (`Both`, `Status Line`, `Window Title`), and migrate selected preset rows to `selected_row_line` (right-side `U+E0B4` cap under Nerd Font ON, `lift_selected_row_contrast`, preserved 5-dot swatch backgrounds, zero BMP PUA when OFF); add/update unit tests in `src/tui/themes.rs` and verify `cargo test --lib tui::themes` passes.

## 2. Integration Verification Across Viewports & Nerd Font Modes

- [x] 2.1 Update and expand integration tests in `tests/tui_shell_and_layout.rs` and `tests/tui_color_picker.rs` (plus any affected assertions in `tests/tui_welcome_themes_host_dialogs.rs` or `tests/tui_e2e_workbench.rs`) covering Nerd Font ON/OFF tight caps, fixed 22-col Mock/Ref/toolbar hit rects, Color Picker swatch caps, and Themes right-capped contrast-lifted rows across `160x45`..`40x12`, then verify `cargo test --lib tui::`, `cargo test --test tui_shell_and_layout --test tui_color_picker`, `cargo test`, and `cargo clippy --all-targets -- -D warnings` pass cleanly.

## Workflow follow-up

- Independently verify Phase 2 via `apply-wave` Step 2 (`VERDICT: PASS`) before archiving.
- Sync specs, archive `epic-4-rounded-pills-ux-wave-1-phase-2-bars-gallery-themes-and-picker-caps`, sync decisions, and check off task `2.2` in `epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights/tasks.md`.
