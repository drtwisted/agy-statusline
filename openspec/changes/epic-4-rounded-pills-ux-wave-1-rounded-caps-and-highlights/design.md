# Design

## Context

Parent Epic `epic-4-rounded-pills-ux` (`D-001`..`D-009`) and Wave 1 Explore Gate (`D-001`..`D-005`) settled all visual, alignment, and fallback decisions for unifying the workbench TUI around:
1. Tight Nerd Font rounded pill caps (`U+E0B6`/`U+E0B4`, zero inner spaces, exact `label + 2` width parity with UTF-8 `" label "`).
2. Uniform tight caps on every solid-fill active selector, preview toolbar control (`Mock`, `Title/Bar Ref`, `+Line`/`-Line`/`Clone`/`Clear`), swatch chip, header/tile badge, and focused/selected action button (in both modal dialogs and list action rows).
3. Full-width right-capped selected item highlights (`Color::DarkGray` over `0..(width - 1)` + `lift_selected_row_contrast` + `U+E0B4` at `width - 1`).
4. Split-edge form row alignment (flush-left label without trailing `:`, flush-right control or checklist check-circle, dimmed `·` leaders on unselected rows, clean spaces on selected rows, and consistent 1-col right gutter under Nerd Font ON for zero horizontal jitter).

All pre-existing `lift_selected_row_contrast` work in `src/tui/style.rs` and callers integrates seamlessly with Wave 1's shared selected-row primitive (and Wave 1 extends contrast lifting to `src/tui/themes.rs` as well).

## Goals / Non-Goals

**Goals:**
- Deliver reusable, unit-tested style primitives in `src/tui/style.rs` (`soft_pill_spans`, `soft_pill_spans_on_bg`, `soft_pill_width`, `selected_action_pill_spans`, `selected_row_line`, `split_form_row_line`) with exact cell-width invariants across Nerd Font ON and OFF.
- Roll out tight rounded caps across top strip, preview toolbar, Widget Gallery, Visual Color Picker, Themes, Window Title strip, Welcome, and Import/Export without breaking hit-rect accuracy or narrow `40x12` layouts.
- Roll out right-capped selected rows, selected rounded-capped action buttons, and split-edge form alignment (with dimmed `·` leaders on unselected rows and flush-right checklists) across Property Inspector, Settings, Host, Welcome, Themes, and Dialogs.
- Keep `cargo test`, `cargo clippy --all-targets -- -D warnings`, and headless `TestBackend` E2E checks green across `160x45`, `120x35`, `80x24`, `60x20`, and `40x12` in both `NerdFontMode::On` and `NerdFontMode::Off`.

**Non-Goals:**
- Codifying `AGENTS.md`, `openspec/config.yaml`, and long-form UX guideline docs (owned by Wave 2: `epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines`).
- Modifying piped statusline / window-title rendering (`src/render/`, `src/widgets/`) or config schema (`schemaVersion: 1`).
- Converting *unselected* `( action )` text pills into solid-fill capped pills.

## Decisions

### 1. Tight Pill Caps with `label + 2` Width Parity and Explicit `cap_bg` Blending (`Epic D-002`, `Epic D-003`)
- **Decision:** Update `soft_pill_spans` in `src/tui/style.rs` and add `soft_pill_spans_on_bg(label, fg, bg, bold, capped_if_nerd, cap_bg, icons)`:
  - When `capped_if_nerd && icons.enabled`: emit `[Span::styled(icons.pill_left, cap_style), Span::styled(label.to_owned(), body_style), Span::styled(icons.pill_right, cap_style)]`, where `cap_style = Style::default().fg(bg)` plus `.bg(cbg)` if `cap_bg == Some(cbg)`.
  - Otherwise: emit `[Span::styled(format!(" {label} "), body_style)]`.
  - `soft_pill_width(label, _capped_if_nerd, _icons)` returns `display_width_plain(label) + 2` identically in both Nerd Font ON and OFF modes!
  - Whenever an allocated rect width `< display_width_plain(label) + 2` (e.g., ultra-narrow `40x12` `●R`/`○R` or truncated labels), callers fall back to uncapped `take_cols` rendering so the label text remains legible.
- **Rationale:** Zero width inflation eliminates dummy outer spaces on inactive top tabs (`chrome.rs`), prevents layout jitter on tab/filter switches, keeps `bottom_header` budgets intact, and prevents dark terminal-default notches around pills nested inside `Color::DarkGray` selected rows (`welcome.rs`, `dialogs.rs`, list action rows).
- **Alternatives considered:** Keeping `+ 4` spaced caps (rejected per user direction); omitting `cap_bg` (rejected: visible dark notches on selected Welcome/Import-Export rows).

### 2. Fixed 22-Col Mock Selector with Tight Arrows and Capped 14-Col Badge (`Wave 1 D-001`)
- **Decision:** In `src/tui/layout.rs` and `src/tui/chrome.rs`:
  - Full Mock layout keeps total width **22 cols**: `"Mock: "` (6) + `"‹"` (1, `mock_prev_rect`) + 14-col `mock_badge_rect` + `"›"` (1, `mock_next_rect`).
  - Inside the 14-col `mock_badge_rect`, the scenario name (up to 12 cols: `"High Context"`, `"Tool Confirm"`) is centered into 12 cols (`format!("{name:^12}")`) and wrapped via `soft_pill_spans(..., Color::Black, Color::Yellow, true, true, icons)` -> `<U+E0B6>` + 12-col centered name + `<U+E0B4>` (14 cols total; `" <12-col> "` when Nerd Font OFF).
  - Compact Mock layout (`< 22` cols available): `"‹"` (1) + centered capped badge (`badge_w >= 4` uses caps over `badge_w - 2`; `< 4` omits caps) + `"›"` (1).
  - `ref_toggle_rect` strips its embedded outer spaces from the raw label (`"○ Title Ref"`, `"● Title Ref"`, `"● Title Ref (auto)"`, `"○ Bar Ref"`, `"● Bar Ref"`, compact `"●Ref"`/`"○Ref"`) and renders via `soft_pill_spans(..., true, icons)` (width `label + 2`, identical to existing `ref_toggle_rect` widths!). Ultra-narrow 2-col `"●R"`/`"○R"` omits caps.
  - All `line_action_rects` (`+Line`, `-Line`, `Clone`, `Clear` and compact `+L`, `-L`, `Cl`, `X`) pass `capped_if_nerd = true` to `soft_pill_spans` (exact same 31-col / 18-col budgets!).
- **Rationale:** Preserves every existing horizontal budget while giving `Mock`, `Title/Bar Ref`, and all 4 preview toolbar buttons crisp tight rounded caps and zero horizontal shifting when cycling scenarios.
- **Alternatives considered:** Shrink-wrapping caps to scenario name length inside 14 cols or dynamically resizing the Mock control (rejected in favor of fixed 22-col stability).

### 3. Cap All Solid-Fill Swatch Chips in Color Picker (`Wave 1 D-002`)
- **Decision:** In `src/tui/color_picker.rs`:
  - `render_tab_strip` passes `capped_if_nerd = active` (`true` for active tab, `false` for inactive text tabs).
  - `render_swatches_body` renders every swatch chip (both active `Color::Cyan` and unselected `Color::DarkGray`) with `U+E0B6` / `U+E0B4` caps (`fg = bg`) directly flanking `● <short_name>` when Nerd Font is ON (width `display_width("● <short_name>") + 2`, identical to `" ● <short_name> "` when OFF).
- **Rationale:** Both active and unselected swatch chips are solid-fill pills, so uniform caps make the Swatches tab cohesive without widening chip wrapping.
- **Alternatives considered:** Capping active Cyan swatch chip only (rejected: leaves DarkGray chips visually rectangular beside the active rounded chip).

### 4. Selected Action Buttons as Tight Rounded-Capped Pills with Fixed Horizontal Slots (`Epic D-007`, `Wave 1 D-003`)
- **Decision:** Add `selected_action_pill_spans(label, fg, bg, cap_bg, icons)` and `action_button_slot_spans(label, selected, fg, selected_fg, selected_bg, cap_bg, fixed_slot, icons)` in `src/tui/style.rs`:
  - **Unselected:** `action_pill_span(label, fg, ...)` -> `"( <label> )"` (width `label_w + 4`).
  - **Selected in horizontal modal rows** (`QuitGuard`, `CorruptOverwrite`, `HostForceOverwrite`, `ImportExport` safety confirm): `fixed_slot = true` renders `" "` + `soft_pill_spans_on_bg(label, selected_fg, selected_bg, true, true, cap_bg, icons)` + `" "` -> total width `label_w + 4`, matching unselected `( <label> )` so sibling buttons never shift horizontally!
  - **Selected in standalone/list action rows** (`Help` Close, `ImportExport` Export/Import/Cancel rows, `Inspector` `+ Add`/`+ Duplicate`/`× Remove`/`Reset label`, `Settings` `× Clear Default Separator`/`× Close`, `Host` hook action rows, `Welcome` `✓ Start Editing`): renders tight `soft_pill_spans_on_bg(label, Color::Black, accent_bg, true, true, Some(Color::DarkGray), icons)` (blending `cap_bg` with the row highlight when inside a highlighted list row, or `None` on standalone dialog buttons), updating `hit_rect` width accordingly.
- **Rationale:** Eliminates background-filled parentheses completely and keeps modal button bars rock-steady as keyboard focus moves across actions.
- **Alternatives considered:** Shrinking modal button slots to `label_w + 2` on focus (rejected: shifts adjacent buttons horizontally).

### 5. Full-Width Right-Capped Selected Rows & Split-Edge Form Rows with Dimmed Leaders (`Epic D-001`, `Epic D-008`, `Wave 1 D-004`, `Wave 1 D-005`)
- **Decision:** Add two composable primitives in `src/tui/style.rs`:
  1. **`selected_row_line(line: Line<'static>, width: u16, icons: TuiIcons) -> Line<'static>`**:
     - Applies `lift_selected_row_contrast(&mut line)`.
     - Ensures every span without an explicit non-Reset background inherits `bg(Color::DarkGray)`.
     - When `icons.enabled && width >= 2`: truncates/pads content to `usize::from(width - 1)` cells with `bg(Color::DarkGray)` padding, then appends `Span::styled(icons.pill_right, Style::default().fg(Color::DarkGray))` (`bg = Reset`) at column `width - 1`.
     - When `!icons.enabled` or `width <= 1`: pads/truncates content to `usize::from(width)` with `bg(Color::DarkGray)` (zero BMP PUA glyphs).
     - Callers render `Paragraph::new(selected_row_line(line, row_rect.width, icons))` WITHOUT an outer `.style(Style::default().bg(Color::DarkGray))` so column `width - 1` keeps transparent/reset background behind the rounded right cap!
  2. **`split_form_row_line(prefix, label, label_style, control_spans, width, selected, icons) -> (Line<'static>, u16)`**:
     - Computes consistent `content_w = if icons.enabled && width >= 2 { width - 1 } else { width }` for **both** unselected and selected rows so right-aligned controls NEVER shift 1 col horizontally when selection moves!
     - Drops trailing `:` from labels (`"Show Icon"`, `"Global Bold"`, `"Foreground"`, `"hide_when: no_vcs"` keeps internal colon in condition tag or displays `"no_vcs"` — keep existing readable label text minus trailing `:`!).
     - Places `prefix` + `label` flush-left, truncating `label` cleanly with `truncate_to_width` if `prefix_w + label_w + 1 + control_w > content_w`.
     - Places `control_spans` flush-right ending at `content_w`, returning `control_start_col = content_w.saturating_sub(control_w)` so callers (`Inspector`, `Settings`) compute exact `color_clear_rects` (`( × )` at the right edge of the control) and numeric stepper split-click bounds accurately!
     - Fills `gap = content_w - left_w - control_w`:
       - When `!selected && gap >= 3`: `" "` + `·`.repeat(`gap - 2`) (`Style::default().fg(Color::DarkGray).add_modifier(Modifier::DIM)`) + `" "`.
       - When `selected` (or `gap < 3`): `" ".repeat(gap)` (so on selected rows the full-width `DarkGray` highlight bar itself cleanly guides the eye from label to control without noisy dots!).
     - Checklist rows (`InspectorRow::HideConditionRow`, `InspectorRow::OptionMultiSelectItem`) pass `semantic_check_circle_span(...)` as `control_spans` so check-circles align flush-right alongside switches and steppers!
- **Rationale:** Guarantees zero horizontal control jitter across selection changes, exact mouse hit-testing on right-aligned `( × )` and steppers, clean contrast on `DarkGray` rows, and uniform right-capped selection across all 6 list views (`Inspector`, `Settings`, `Themes`, `Host`, `Welcome`, `Import/Export`).

### 6. Atomic Three-Phase Decomposition (`Wave 1 D-005`)
Wave 1 decomposes into three sequential, independently testable Tier 3 phase handoffs carrying the full parent wave prefix (`epic-4-rounded-pills-ux-wave-1`):

| Phase | Change Name | Scope & Ownership | Verification |
|---|---|---|---|
| **Phase 1** | `epic-4-rounded-pills-ux-wave-1-phase-1-pill-row-and-form-primitives` | `src/tui/style.rs` (tight `soft_pill_spans`/`soft_pill_spans_on_bg`/`soft_pill_width`, `selected_action_pill_spans`/`action_button_slot_spans`, `selected_row_line`, `split_form_row_line` + span truncation/width helpers) and exhaustive unit tests in `src/tui/style.rs` | `cargo test --lib tui::style` & `cargo clippy --all-targets -- -D warnings` |
| **Phase 2** | `epic-4-rounded-pills-ux-wave-1-phase-2-bars-gallery-themes-and-picker-caps` | Roll out tight rounded caps & right-capped rows across `src/tui/layout.rs` (fixed 22-col Mock with 1-col arrows, tight top-strip tab pitch), `src/tui/chrome.rs` (top strip tabs/`1`/`Settings`/badges, bottom header `Mock`/`Ref`/`+Line`/`-Line`/`Clone`/`Clear`, Window Title strip chips), `src/tui/gallery.rs` (category filter tabs & `ACTIVE` tile badge), `src/tui/color_picker.rs` (active tab pill & all swatch chips), and `src/tui/themes.rs` (kind filter tabs, apply scope pills, right-capped contrast-lifted preset rows) + unit/integration test updates (`tests/tui_shell_and_layout.rs`, `tests/tui_color_picker.rs`) | `cargo test --lib tui::` & `cargo test --test tui_shell_and_layout --test tui_color_picker` & `cargo clippy --all-targets -- -D warnings` |
| **Phase 3** | `epic-4-rounded-pills-ux-wave-1-phase-3-form-alignment-buttons-and-e2e` | Roll out split-edge form alignment (flush-left labels without trailing `:`, dimmed `·` leaders on unselected rows, flush-right controls & checklists), right-capped selected rows, and tight rounded-capped selected action buttons (fixed modal slots + list action rows with nested `cap_bg`) across `src/tui/inspector.rs`, `src/tui/settings.rs`, `src/tui/host_tab.rs`, `src/tui/welcome.rs`, and `src/tui/dialogs.rs`; update & expand `tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_settings_window.rs`, `tests/tui_welcome_themes_host_dialogs.rs`, and `tests/tui_e2e_workbench.rs` across `40x12`..`160x45` and Nerd Font On/Off | `cargo test` & `cargo clippy --all-targets -- -D warnings` |

## Risks / Trade-offs

- **Truncating rich styled `Line<'static>` inside `selected_row_line`:** `themes.rs` rows include multi-span 5-dot swatches with optional `use_theme_bg` backgrounds, and `welcome.rs`/`dialogs.rs` rows embed nested capped pills (`cap_bg = Color::DarkGray`). **Mitigation:** `selected_row_line` preserves explicit non-`Reset` backgrounds on child spans (only defaulting `None`/`Some(Color::Reset)` span backgrounds to `Color::DarkGray`) and truncates cleanly by terminal column width (`display_width_plain`) to `width - 1` before appending `U+E0B4`.
- **Hit-testing numeric steppers and color clear pills after flush-right alignment:** `Inspector` and `Settings` split-click numeric steppers on the row midpoint (`rect.x + rect.width / 2`) or click `( × )` via `color_clear_rects`. **Mitigation:** `split_form_row_line` returns `control_start_col`, so `format_compact_color_row` offsets `clear_offset` cleanly to the right-aligned `( × )` pill and stepper clicks continue working reliably across both wide and narrow widths.
- **Wide test suite churn on formatting assertions:** Existing tests check inline `"label: value"` strings, `" 1 "` / `expected_base + 4` pill widths, and `"( Save & Quit )"` selected styling. **Mitigation:** Phase 1 updates `style.rs` unit tests, Phase 2 updates chrome/gallery/themes/color-picker tests, and Phase 3 updates inspector/settings/host/welcome/dialogs & E2E tests while preserving all behavioral assertions.
