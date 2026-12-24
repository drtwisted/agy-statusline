# Tasks

## 1. Shell Chrome, Layout & Widget Gallery (Option A Rounded + Soft Pills)

- [x] 1.1 Migrate `src/tui/layout.rs` and `src/tui/chrome.rs` to Option A rounded chrome: soft pill `1` top navigation strip (with 1-cell Nerd Font rounded caps `\u{e0b6}`/`\u{e0b4}` on the active tab when `show_tab_icons` is enabled, uniform pill pitch so tabs never jitter, `•` dirty dot, soft pill `Settings`), exact `tab_rects`/`settings_button_rect` alignment in both Nerd Font ON and OFF modes, `rounded_block` frames for `2 <Tab>`, `3 Property Inspector` / `Theme Details` / `Host Diagnostics` / `Inspector Overlay`, and `Window Title Strip` (with soft pill title chips), `‹ ›` mock steppers and soft pill line actions / interaction & preview badges in `4 Live Preview`, and `·`-delimited footer.
- [x] 1.2 Migrate `src/tui/gallery.rs` to Option A rounded cards and soft pills: `rounded_block` widget tiles (`╭─ 1 · <Name> ─╮` with soft `ACTIVE` badge), UTF-8 `⌕` / Nerd Font search bar prefix, and soft pill category filter bar (`● All` active pill, padded inactive pills) with aligned `category_rects`.

## 2. Property Inspector Semantic Controls

- [x] 2.1 Migrate `src/tui/inspector.rs` to Option A soft pills and color-coded semantic controls: soft pill action buttons (`( + Add to Line )`, `( + Add to Title )`, `( + Duplicate )`, `( × Remove )`, `( Reset label )`) with aligned click rects, `section_divider_line` (`── Title ──`) section headers, `stepper_text` (`‹ val ›`) steppers, `semantic_switch_spans` for `OptionBool`, `semantic_check_circle_span` for `OptionMultiSelectItem` and `HideConditionRow`, and `semantic_tri_bool_span` (`◐ Inherit` / `● On` / `○ Off`) for `CommonTriBool`.

## 3. Themes, Host, Settings, Welcome & Modal Dialogs

- [x] 3.1 Migrate `src/tui/themes.rs` and `src/tui/host_tab.rs`: soft pill filter tabs, scope chips, and action buttons (`( ✓ Apply )`, `( Reset )`, Host lifecycle actions) with aligned hit rects; color-coded `semantic_switch_spans` for `Theme BG` and `Stack Default`; `stepper_text` for numeric steppers; `section_divider_line` headers; and rounded `● OK` / `▲ WARN` / `× ERR` (or Nerd Font) Host status badges.
- [x] 3.2 Migrate `src/tui/settings.rs`: `rounded_block` Settings modal frame, clickable soft pill `( × Close )`, `section_divider_line` headers, `stepper_text` (`‹ val ›`) steppers, and color-coded `semantic_switch_spans` for all 7 binary preferences and global toggles (`welcome_dismissed`, `drag_and_drop`, `hover_feedback`, `use_theme_bg`, `global_bold`, `minimalist`, `inherit_colors`).
- [x] 3.3 Migrate `src/tui/welcome.rs` and `src/tui/dialogs.rs`: `rounded_block` frames for Welcome, Import/Export, `F8` Corrupt Recovery, Unsaved Changes Quit Guard, Host Force Overwrite, and `?` Help; soft pill `( × Close )`, preset/mode chips, and action buttons with aligned hit rects; `stepper_text` for `Nerd Font`; and color-coded `semantic_switch_spans` for Welcome binary toggles (`Drag & Drop`, `Don't Show Again`, and `agy` hook setup toggles).

## 4. Integration, E2E & Quality Verification

- [x] 4.1 Update and expand unit, integration, and headless `TestBackend` E2E tests across `src/tui/*.rs` and `tests/tui_*.rs` (`tui_shell_and_layout.rs`, `tui_gallery_inspector_and_interaction.rs`, `tui_settings_window.rs`, `tui_welcome_themes_host_dialogs.rs`, `tui_e2e_workbench.rs`) verifying `BorderType::Rounded` (`╭─╮╰─╯`) frames, soft pills and Nerd Font pill caps, aligned mouse hit rects, color-coded switches/check-circles/tri-state controls, and zero-overlap invariants across `40x12`, `60x20`, `80x24`, `120x35`, and `160x45`.
- [x] 4.2 Run `cargo test` and `cargo clippy --all-targets -- -D warnings` and confirm every test passes with zero warnings.
