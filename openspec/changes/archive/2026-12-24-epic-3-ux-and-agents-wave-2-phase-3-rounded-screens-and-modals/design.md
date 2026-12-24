# Design

## Context

Phase 1 (`epic-3-ux-and-agents-wave-2-phase-1-rounded-chrome-primitives`) introduced shared UTF-8 rounded primitives in `src/tui/style.rs` (`rounded_block`, `rounded_block_plain`, `soft_pill_spans`, `soft_pill_width`, `action_pill_span`, `semantic_switch_spans`, `semantic_check_circle_span`, `semantic_tri_bool_span`, `section_divider_line`, `stepper_text`) and updated `TuiIcons` in `src/tui/icons.rs`. Phase 2 (`epic-3-ux-and-agents-wave-2-phase-2-separated-live-preview`) migrated the `[4]` Live Preview dock to strict tab-based separation with rounded borders and the session-only `v` Reference toggle.

Phase 3 completes Wave 2 by migrating every remaining workbench chrome region, screen, modal, and dialog to the approved **Option A Full Rounded + Soft Pills** design language (`D-001`, `D-002`) while keeping mouse hit rects pixel-aligned across `NerdFontMode::Off` and `NerdFontMode::On` and preserving zero-overlap geometry across `40x12`, `60x20`, `80x24`, `120x35`, and `160x45`.

## Goals / Non-Goals

**Goals:**
- Replace every remaining `Block::default().borders(Borders::ALL)` across `src/tui/` with `rounded_block` / `rounded_block_plain` (`BorderType::Rounded`, `╭─╮╰─╯`).
- Retire legacy square-bracket chrome (`[1]`, `[Status Line]`, `[Settings]`, `[+Line]`, `[All]`, `[+ Add]`, `[+ Duplicate]`, `[Remove]`, `[Close]`, `[Apply]`, `[x]`/`[ ]`, `< val >`, `|`) in favor of soft pills (`soft_pill_spans` / `action_pill_span`), Nerd Font rounded pill caps (`\u{e0b6}`/`\u{e0b4}`) on active tabs and interaction/preview badges when Nerd Font is enabled, `── Section ──` dividers, `‹ val ›` steppers, `•` dirty dot, `·` footer separators, and color-coded semantic switches/check-circles/tri-state indicators.
- Keep `WorkbenchLayout::compute_for_frame` top-strip and bottom-header hit rects (`tab_rects`, `settings_button_rect`, `mock_prev_rect`, `mock_badge_rect`, `mock_next_rect`, `ref_toggle_rect`, `line_action_rects`) exact-width aligned with rendered soft pills in both Nerd Font ON and OFF modes.
- Update and expand unit, integration, and headless `TestBackend` E2E tests across `tests/tui_*.rs` and `src/tui/*.rs` without weakening any behavioral or layout-invariant assertions.

**Non-Goals:**
- Building the 3-tab Visual Color Picker modal or collapsing Inspector/Settings color rows (owned by Wave 3).
- Changing keyboard shortcuts, config schema, undo/redo semantics, or Wave 2 Phase 2 preview separation semantics.

## Architecture & Per-Module Migration

### 1. Chrome & Layout (`src/tui/layout.rs`, `src/tui/chrome.rs`)
- **Top Strip (`1`)**:
  - Render numeric focus badge `1` as a soft pill (` 1 ` with focus highlight when `TopStrip` focused, width 3 + 1 space gap = 4 cols, or matching exact computed prefix width).
  - Render each tab (`Status Line`, `Window Title`, `Themes`, `Host: agy`) using `soft_pill_spans`: active tab uses `capped_if_nerd = true` (1-cell `\u{e0b6}` / `\u{e0b4}` caps when `layout.show_tab_icons` is true) and bold green/black highlight; inactive tabs render as soft padded labels (`" <icon><label> "`).
  - Compute `tab_rects` and `settings_button_rect` in `compute_top_strip_hit_rects` using `soft_pill_width` (accounting for the active tab's optional Nerd Font caps, or passing `active_tab: WorkbenchTab` / reserving exact rendered width so `tab_rects` never drift from rendered pixels!).
    - Specifically: pass `active_tab: WorkbenchTab` (or compute `compute_for_frame` with exact pill width—note `WorkbenchLayout::compute_for_frame` is called from `src/tui/mod.rs` and tests; keep `compute` / `compute_for_frame` backward-compatible by adding an optional active-tab-aware helper or uniform pill-cap width, OR notice: if `soft_pill_width(label, active && show_tab_icons, icons)` is used, `tab_rects` depends on which tab is active when `show_tab_icons == true`, whereas if `compute_top_strip_hit_rects` knows `active_tab` via a new field or method—wait: let's check how `compute_for_frame` is called!).
    - Even cleaner: `compute_for_frame` does NOT take `active_tab` today, AND notice if active tab adds 2 cap columns while inactive tabs don't, passing `active_tab` into `compute_for_frame` would change its signature (or we can add `compute_for_app` / `with_active_tab`, OR check if `compute_for_frame` only has callers inside the crate!). Since `src/tui/layout.rs` is internal to the crate (or `pub` in `lib.rs`? Let's keep `compute` and `compute_for_frame` signatures intact for compatibility, AND add `active_tab` awareness via a `pub fn compute_for_workbench(...)` or pad inactive tabs by 1 space on each side when `show_tab_icons` is true so total tab pitch is identical regardless of which tab is active!).
    - Wait: think how smart reserving 1-cell cap slots (spaces when inactive, `\u{e0b6}`/`\u{e0b4}` when active) when `show_tab_icons == true` is! When `show_tab_icons == true`, every tab pill occupies `soft_pill_width(tab_label, true, icons)` (active draws `\u{e0b6}`/`\u{e0b4}` caps; inactive draws `" "` padding on the cap cells), which means **tabs NEVER jitter horizontally when switching tabs** AND `compute_for_frame` keeps its exact signature AND `tab_rects` stays 100% pixel-exact! Let's also check `show_tab_icons` threshold width (`>= 84` or computed dynamically from required width) so tabs + `Settings` never clip when caps are active.
  - Dirty indicator: render ` •` (`Color::LightRed`, bold) instead of ` *`.
  - Settings button: render as soft pill `" <icon>Settings "` (`soft_pill_spans`, highlighted when `app.settings.open`).
- **Middle Workspace Panes (`2` and `3`) & Window Title Strip**:
  - Replace `Block::default().borders(Borders::ALL)` with `rounded_block`:
    - `2 <Tab>` (e.g. ` 2 Status Line `, ` 2 Window Title `, ` 2 Themes `, ` 2 Host: agy `)
    - `3 Property Inspector` / `3 Theme Details` / `3 Host Diagnostics` / `3 Inspector Overlay (Esc/Tab)`
    - `Window Title Strip (sep=..., max=...)` with `rounded_block`, and replace `[1:preview]` square-bracket chips with soft padded pills (` 1:preview `) and ` PLACE @ N ` pill indicator.
- **Bottom Preview Header (`4`) & Footer**:
  - Update `bottom_header` mock arrows from `< ` / ` >` to `‹ ` / ` ›` (and compact `‹` / `›`), render active interaction/preview badges (`ACTIVE`, `SWAP`, `PLACE`, `PREVIEW: <name>`) as soft pills (with Nerd Font caps when `icons.enabled` and space permits), and render `line_action_rects` (`+Line`, `-Line`, `Clone`, `Clear` / compact `+L`, `-L`, `Cl`, `X`) as soft padded pills (` +Line ` etc.) matching `compute_line_action_rects` widths (exact same cell width `label.len() + 2`!).
  - Update `render_footer` to use ` · ` (`U+00B7`) separators instead of ` | ` and clean keycap hints (`1-4 Focus · hjkl Move · v Ref · , Settings · ? Help · Ctrl+S Save · q Quit`).

### 2. Widget Gallery (`src/tui/gallery.rs`)
- Replace tile `Block::default().borders(Borders::ALL)` with `rounded_block` (`╭─ 1 · Agent State ─╮`, with soft `ACTIVE` badge instead of `[ACTIVE]`).
- Search bar: always prefix with `icons.search` (`⌕` when UTF-8, `\u{f002}` when Nerd Font): `⌕ Search (/): ...`.
- Category bar: render `All` and category chips as soft pills (`● All` when active, soft padded pill ` Agent ` when inactive) without square brackets, with `category_rects` matching exact rendered pill widths.

### 3. Property Inspector (`src/tui/inspector.rs`)
- Action buttons: render `( + Add to Line )`, `( + Add to Title )`, `( + Duplicate )`, `( × Remove )`, `( Reset label )` using `action_pill_span` (or soft pill highlight when selected) and keep hit rects exact.
- Section headers (`Widget Options`, `Common Styling`, `Hide When (E7)`, `v2 Extensions`, etc.): render with `section_divider_line(title, inner_w)`.
- Steppers (`OptionEnum`, `OptionInt`, `OptionGlyph`, `CommonColor`, `TitleMaxLength`, etc.): render with `stepper_text` (`‹ value ›`).
- Binary toggles (`OptionBool`): render with `semantic_switch_spans(val, "On", "Off", icons)`.
- Multi-select & Hide-When checklists (`OptionMultiSelectItem`, `HideConditionRow`): render with `semantic_check_circle_span(checked, icons)` (green bold `◉`/`\u{f058}` vs dark gray `○`/`\u{f10c}`).
- Tri-state overrides (`CommonTriBool`: `bold`, `dim`, `italic`, `underline`, `raw`, `merge_with_previous`): render with `semantic_tri_bool_span(val, icons)` (`◐ Inherit` / `● On` / `○ Off`).
- Keep label badges (`ctx (default)`, `(none)`, `(hidden)`, `custom`) clean and readable without square-bracket clutter while keeping clear editing affordance (`<buf>_` when capturing).

### 4. Themes & Host Tabs (`src/tui/themes.rs`, `src/tui/host_tab.rs`)
- **`themes.rs`**:
  - Filter tabs (`All`, `Layout`, `Color`, `Compound`), scope chips (`Lines Only`, `Lines + Title`, `Colors Only`, `Full`), and action buttons (`( ✓ Apply )`, `( Reset )`) rendered as soft pills without square brackets, with exact hit rects.
  - `Theme BG` toggle rendered with `semantic_switch_spans(use_theme_bg, "Solid", "Transparent", icons)` with exact clickable rect.
  - Section headers in Theme Details rendered with `section_divider_line`.
- **`host_tab.rs`**:
  - Action buttons (`Install`, `Uninstall`, `Restore Previous`, `Refresh`, etc.) rendered as soft pills (`action_pill_span` / `soft_pill_spans`) with exact hit rects.
  - `Stack Default` (`stack_with_default`) toggle rendered with `semantic_switch_spans(val, "On", "Off", icons)`.
  - `Padding` stepper rendered with `stepper_text`.
  - Host status/doctor badges use `icons.status_ok` (`● OK`), `icons.status_warn` (`▲ WARN`), `icons.status_error` (`× ERR`) without square-bracket `[OK]`/`[WARN]`/`[ERR]` wrappers.
  - Section headers rendered with `section_divider_line`.

### 5. Modals & Dialogs (`src/tui/settings.rs`, `src/tui/welcome.rs`, `src/tui/dialogs.rs`)
- **`settings.rs`**:
  - Window frame uses `rounded_block(" Settings ", ...)`.
  - Top-right close button uses soft pill `( × Close )` with exact `close_rect`.
  - Section headers use `section_divider_line`; enum/int steppers (`Nerd Font`, `Color Level`, `Number Format`, `Padding`, etc.) use `stepper_text` (`‹ val ›`).
  - All 7 binary toggles (`welcome_dismissed`, `drag_and_drop`, `hover_feedback`, `use_theme_bg`, `global_bold`, `minimalist`, `inherit_colors`) render using `semantic_switch_spans` (appropriate On/Off or Solid/Transparent labels).
- **`welcome.rs`**:
  - Window frame uses `rounded_block(" Welcome to agy-statusline ", ...)`.
  - Starter Layout/Color preset chips and primary confirm/dismiss buttons (`( ✓ Enter Workbench )`, `( × Close )`) render as soft pills with aligned hit rects.
  - `Nerd Font` selector uses `stepper_text` (`‹ Auto ›`, `‹ On ›`, `‹ Off ›`).
  - Binary toggles (`Drag & Drop`, `Don't Show Again`, and `agy` hook setup toggles) render using `semantic_switch_spans`.
- **`dialogs.rs`**:
  - All 5 modal overlays (`Import/Export`, `F8 Corrupt Recovery`, `Unsaved Changes Quit Guard`, `Host Force Overwrite`, `? Help`) use `rounded_block`.
  - Close button helper `render_close_button` renders soft pill `( × Close )` and returns its exact hit rect.
  - Action button helper `render_action_buttons_row` renders soft pills (`( Save & Quit )`, `( Discard & Quit )`, `( Cancel )`, etc.) with exact hit rects.
  - Mode/format selectors in Import/Export use soft pills (`Replace` / `Merge`, `Import` / `Export`).

## Testing Strategy

- **Unit tests** inside `src/tui/{layout,chrome,gallery,inspector,themes,host_tab,settings,welcome,dialogs}.rs`: verify rounded corners (`╭`/`╮`/`╰`/`╯`), soft pill hit rects under `NerdFontMode::Off` and `NerdFontMode::On`, and semantic switches/check-circles/tri-state spans.
- **Integration & E2E tests** (`tests/tui_shell_and_layout.rs`, `tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_settings_window.rs`, `tests/tui_welcome_themes_host_dialogs.rs`, `tests/tui_e2e_workbench.rs`): update any legacy `[bracket]` / `[x]` / `┌─┐` assertions to verify Option A rounded chrome, soft pills, color-coded switches/check-circles, and aligned mouse clicks across `40x12`, `60x20`, `80x24`, `120x35`, and `160x45`.
- **Full verification commands:** `cargo test` and `cargo clippy --all-targets -- -D warnings`.
