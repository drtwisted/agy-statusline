# Design

## Context

See `proposal.md` for motivation and parent Wave 1 `openspec/changes/epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights/design.md` (`D-001`..`D-005`). Phase 1 shipped `soft_pill_spans_on_bg`, `selected_action_pill_spans`, `action_button_slot_spans`, `selected_row_line`, and `split_form_row_line` in `src/tui/style.rs`, and Phase 2 rolled out tight rounded caps across bars, Gallery, Color Picker, and Themes (including right-capped Themes preset rows).

Phase 3 completes Wave 1 by migrating all remaining form views, list highlights, and modal/list action buttons across `src/tui/{inspector,settings,host_tab,welcome,dialogs}.rs` and verifying the entire workbench end-to-end across `160x45`, `120x35`, `80x24`, `60x20`, and `40x12` in both `NerdFontMode::On` and `NerdFontMode::Off`.

Note: The working tree already contains pre-existing uncommitted `lift_selected_row_contrast` edits in `src/tui/{host_tab,inspector,settings,welcome}.rs` and `tests/tui_gallery_inspector_and_interaction.rs`. Migrating those rows to `selected_row_line` supersedes the manual per-screen `lift_selected_row_contrast` + outer `bg(Color::DarkGray)` calls cleanly because `selected_row_line` runs `lift_selected_row_contrast` internally.

## Goals / Non-Goals

**Goals:**
- Migrate all form rows and checklists across Inspector, Settings, Host, Welcome, and Import/Export to `split_form_row_line` (flush-left labels without trailing `:`, dimmed `·` leaders on unselected rows, clean spaces on selected rows, flush-right controls & check-circles, zero horizontal jitter across selection changes).
- Migrate all highlighted list rows across Inspector, Settings, Host, Welcome, and Import/Export to `selected_row_line` (rendering WITHOUT outer `Style::default().bg(Color::DarkGray)` so column `width - 1` keeps `Color::Reset` behind `U+E0B4`).
- Migrate all selected action buttons across Inspector, Settings, Host, Welcome, and Dialogs (`QuitGuard`, `CorruptOverwrite`, `HostForceOverwrite`, `ImportExport`, `Help`) to `action_button_slot_spans` / `selected_action_pill_spans` (fixed `label_w + 4` horizontal modal slots; compact `label_w + 2` list action pills with `cap_bg = Some(Color::DarkGray)` inside selected list rows).
- Preserve pixel-exact mouse hit-testing for color clear `( × )`, numeric steppers, list action rows, and modal dialog buttons across all viewports.
- Expand unit, integration, and E2E tests (`tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_settings_window.rs`, `tests/tui_welcome_themes_host_dialogs.rs`, `tests/tui_e2e_workbench.rs`) so `cargo test` and `cargo clippy --all-targets -- -D warnings` pass cleanly.

**Non-Goals:**
- Codifying `AGENTS.md`, `openspec/config.yaml`, or guideline docs (owned by Wave 2).
- Converting *unselected* `( action )` text pills into solid-fill capped pills.

## Decisions

### 1. Property Inspector (`src/tui/inspector.rs`)
- **Split-edge form rows (`split_form_row_line`):**
  - `OptionBool`, `OptionEnum`, `OptionInt`, `OptionText`, `OptionGlyph`, `CommonLabel`, `CommonTriBool`, `CommonMerge`, `CommonPaddingInfo`, `CommonPriority`, `CommonNumberFormatMode`, `CommonNumberFormatDecimals`, `TitleSeparator`, `TitleMaxLength` all build flush-right `control_spans` and call `split_form_row_line(prefix, label, key_style, control_spans, row_width, highlighted, icons)`.
  - Checklists (`OptionMultiSelectItem` and `HideConditionRow`): pass `vec![semantic_check_circle_span(checked, icons)]` as `control_spans` so check-circles align flush-right alongside switches and steppers! For `OptionMultiSelectItem`, use indented prefix `format!("{prefix}  ")` and `variant_label`; for `HideConditionRow`, use `prefix` and `format!("hide_when: {}", hide_condition_label(*condition))` (note: internal colon in `hide_when: no_vcs` is preserved by `strip_suffix(':')`, which only strips a trailing colon).
- **Compact Color Row (`format_compact_color_row`):**
  - Accept `width: u16` and build `control_spans` containing: swatch dot + color display text (or `Inherit`), `"  "`, `action_pill_span("Pick", Color::Cyan, highlighted)`, `"  "`, and `clear_span = action_pill_span("\u{00d7}", ..., false)`.
  - Call `split_form_row_line(prefix, label, key_style, control_spans, width, highlighted, icons) -> (line, control_start_col)`.
  - Compute `clear_offset = control_start_col.saturating_add(clear_rel_offset)` where `clear_rel_offset` is the width of the spans inside `control_spans` preceding `clear_span`. This keeps `app.inspector.color_clear_rects` and `app.settings.color_clear_rects` pixel-exact on the right-aligned `( × )` pill!
- **Selected rows & Action rows:**
  - Action rows (`ActionAddToLine`, `ActionAddToTitle`, `ActionDuplicateBarWidget`, `ActionDuplicateTitleWidget`, `ActionRemoveBarWidget`, `ActionRemoveTitleWidget`, `CommonLabelReset`):
    - Use `action_button_slot_spans(label, highlighted, fg, unselected_bold, Color::Black, accent_bg, Some(Color::DarkGray), false, icons)` (compact slot inside the highlighted row, with `cap_bg = Some(Color::DarkGray)` so caps blend seamlessly into the `DarkGray` selected bar).
    - Update `hit_rect` width for action rows: when `highlighted`, pill width is `label_w + 2`; when unselected, pill width is `label_w + 4` (or keep full `row_rect` / exact pill bounds so clicking the pill always hits accurately!). Note: keeping `pill_w` matched to rendered pill width (`if is_selected && insp_focused { label_w + 2 } else { label_w + 4 }`) ensures exact pill hit-testing on action rows.
  - When `is_selected && insp_focused`: render `Paragraph::new(selected_row_line(line, row_rect.width, icons))` WITHOUT outer `.style(Style::default().bg(Color::DarkGray))`.
  - When `is_selected && !insp_focused`: keep `Style::default().add_modifier(Modifier::BOLD)`.

### 2. Settings Window (`src/tui/settings.rs`)
- Migrate all form rows (`PrefWelcomeDismissed`, `PrefDragAndDrop`, `PrefHoverFeedback`, `GlobalNerdFont`, `GlobalUseThemeBg`, `GlobalPaddingLeft`, `GlobalPaddingRight`, `GlobalDefaultSeparator`, `GlobalColorLevel`, `GlobalNumberFormatMode`, `GlobalNumberFormatDecimals`, `GlobalBold`, `GlobalMinimalist`, `GlobalInheritColors`, `V2GlobalSlot`) to `split_form_row_line(..., inner.width, selected, icons)`.
- Pass `inner.width` to `format_compact_color_row` for `GlobalColorRow` so `app.settings.color_clear_rects` aligns with the flush-right `( × )`.
- Action rows (`GlobalDefaultSeparatorClear`, `ActionClose`): render via `action_button_slot_spans(..., selected, ..., Color::Black, accent_bg, Some(Color::DarkGray), false, icons)` (e.g. `Color::Cyan` accent for `× Close`, `Color::Yellow` or `Color::Gray` for `× Clear Default Separator`).
- Selected row rendering: when `selected`, render `Paragraph::new(selected_row_line(line, row_rect.width, icons))` WITHOUT outer `.style(Style::default().bg(Color::DarkGray))`.

### 3. Host Tab (`src/tui/host_tab.rs`)
- Migrate `StatusLineSummary`, `TitleSummary`, `StatusLinePadding`, `StatusLineStackWithDefault` to `split_form_row_line` (prefix `icons.row_prefix(selected)` or `"  "` consistent across rows; flush-left label without trailing `:`, flush-right summary/stepper/switch).
- Migrate action rows (`StatusLineInstall`, `StatusLineToggleEnabled`, `StatusLineUninstall`, `StatusLineRestorePrevious`, `TitleInstall`, `TitleToggleEnabled`, `TitleUninstall`, `TitleRestorePrevious`, `RefreshDoctor`) to `action_button_slot_spans(..., selected, fg, unselected_bold, Color::Black, selected_bg, Some(Color::DarkGray), false, icons)` (using the row's semantic accent color for `selected_bg`, e.g. `Green`/`Yellow`/`Cyan`/`LightRed`/`Gray`, ensuring high contrast with `Color::Black` text).
- Selected row rendering: when `selected`, render `Paragraph::new(selected_row_line(line, row_rect.width, icons))` WITHOUT outer `bg(Color::DarkGray)`.

### 4. Welcome Modal (`src/tui/welcome.rs`)
- Pass `inner.width` into `format_welcome_row`.
- Migrate `StarterPreset`, `StarterColor`, `NerdFont`, `DragAndDrop`, `HookStatusLine`, `HookTitle`, `DontShowAgain` to `split_form_row_line`:
  - For `StarterPreset` and `StarterColor`: render the selector pill via `soft_pill_spans_on_bg(&stepper_text(&label), pill_fg, pill_bg, selected, true, selected.then_some(Color::DarkGray), icons)` so the pill has tight rounded caps AND blends cleanly inside the selected `DarkGray` row! (For `StarterColor`, append the 5-dot swatch spans right after the pill inside `control_spans`.)
- `StartEditing`: render via `action_button_slot_spans("\u{2713} Start Editing", selected, Color::Green, true, Color::Black, Color::Green, Some(Color::DarkGray), false, icons)`.
- Selected row rendering: when `selected`, render `Paragraph::new(selected_row_line(line, row_rect.width, icons))` WITHOUT outer `bg(Color::DarkGray)`.

### 5. Modal Dialogs (`src/tui/dialogs.rs`)
- **`render_action_buttons_row`** (`QuitGuard`, `CorruptOverwrite`, `HostForceOverwrite`):
  - Pass `icons: TuiIcons` into `render_action_buttons_row`.
  - Compute slot width `w = u16::try_from(display_width_plain(label).saturating_add(4)).unwrap_or(0).min(right.saturating_sub(cursor))` (fixed `label_w + 4` slot!).
  - When `idx == selected && w >= soft_pill_width(label, true, icons).saturating_add(2)`: render `Line::from(action_button_slot_spans(label, true, Color::White, false, Color::Black, Color::Cyan, None, true, icons))` -> `" "` + `<U+E0B6><label><U+E0B4>` + `" "` (exact `label_w + 4` width, zero horizontal shift of sibling buttons!). If `w` is clamped narrower on tiny viewports, fall back cleanly to `selected_action_pill_spans` or clipped solid style.
  - When `idx != selected`: render `action_pill_span(label, Color::White, false)`.
- **`ImportExport` safety confirmation buttons** (`Confirm Import (v2)` / `Cancel`):
  - Use `action_button_slot_spans(..., selected, ..., None, true, icons)` with fixed `label_w + 4` slots so neither button shifts when toggling focus between `Confirm` (`Color::Green`) and `Cancel` (`Color::Yellow`).
- **`ImportExport` main dialog rows (`0..5`):**
  - Rows `0` (`Mode`), `1` (`Import Mode`), `2` (`File Path`): migrate to `split_form_row_line` (flush-left label without trailing `:`, flush-right controls, dimmed `·` leaders when unselected, spaces when selected).
  - For active selector pills (`Export`/`Import`, `Replace`/`Merge (RFC 7396)`): use `soft_pill_spans_on_bg(..., is_active, is_active, selected.then_some(Color::DarkGray), icons)` so active solid-fill pills get tight rounded caps and blend seamlessly with `DarkGray` when that row is selected!
  - Render selected rows `0..3` via `selected_row_line(line, render_rect.width, icons)` WITHOUT outer `bg(Color::DarkGray)`.
  - Action rows `3` (`Export`/`Import`) and `4` (`Cancel`): when selected, render via `selected_action_pill_spans(label, Color::Black, Color::Cyan, None, icons)` (standalone button row with no `DarkGray` row bar, matching existing `idx < 3` row highlight behavior) and update `hit_w` to match rendered width (`label_w + 2` selected vs `label_w + 4` unselected).
- **`Help` dialog bottom `× Close` button:**
  - Always highlighted/focused action button: render via `selected_action_pill_spans("\u{00d7} Close", Color::Black, Color::Cyan, None, icons)` and update `close_w = soft_pill_width("\u{00d7} Close", true, icons).min(inner.width)` so `dlg.close_action_rect` matches the tight pill width!

## Risks / Trade-offs

- **Existing string assertions checking `"label: value"` or `"( Save & Quit )"`:** Multiple unit and integration tests assert old inline `"Global Bold: "` or `"( × Close )"` strings. **Mitigation:** Update assertions systematically across `src/tui/{inspector,settings,host_tab,welcome,dialogs}.rs` and `tests/tui_*.rs` while preserving every behavioral and mouse hit-test assertion and adding explicit assertions for flush-left/flush-right alignment, dimmed `·` leaders (present unselected, absent selected), right-capped `U+E0B4` rows, and tight rounded-capped selected action buttons in both `NerdFontMode::On` and `NerdFontMode::Off`.
- **Numeric stepper mouse split-click in `Inspector` and `Settings`:** Both split-click on `col < rect.x + rect.width / 2` (decrement) vs `>=` (increment), which spans the full row width regardless of control position. **Mitigation:** Keep full-row `hit_rect` for stepper rows while keeping `color_clear_rects` anchored strictly on the flush-right `( × )` pill via `control_start_col`.
