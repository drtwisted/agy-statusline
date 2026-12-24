# Design

## Context

See `proposal.md` for motivation and parent Wave 1 `openspec/changes/epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights/design.md` (`D-001`..`D-005`). Phase 1 landed tight `label + 2` `soft_pill_spans`/`soft_pill_spans_on_bg`/`soft_pill_width` and `selected_row_line` in `src/tui/style.rs` (and already removed the obsolete dummy outer spaces on inactive top tabs in `src/tui/chrome.rs`).

Phase 2 rolls those tight rounded-cap primitives out across the top strip, `4 Live Preview` dock (`Mock`, `Ref`, `+Line`/`-Line`/`Clone`/`Clear`), Window Title strip, Widget Gallery, Visual Color Picker, and Themes browser (including right-capped contrast-lifted Themes preset rows).

## Goals / Non-Goals

**Goals:**
- Enable tight rounded caps (`capped_if_nerd = true`) on every solid-fill pill across `src/tui/chrome.rs`, `src/tui/gallery.rs`, `src/tui/color_picker.rs`, and `src/tui/themes.rs`.
- Refactor the full `Mock` selector in `src/tui/layout.rs` and `src/tui/chrome.rs` to fixed 22 cols: `"Mock: "` (6) + `"‹"` (1) + 14-col tight-capped centered badge + `"›"` (1), and cap compact Mock badges when `badge_w >= 4`.
- Migrate Themes preset row selection in `src/tui/themes.rs` to `selected_row_line`, preserving 5-dot swatch backgrounds and lifting dimmed/dark-gray contrast.
- Keep all mouse hit rects exact and non-overlapping from `160x45` down to `40x12` under both `NerdFontMode::On` and `NerdFontMode::Off`.

**Non-Goals:**
- Form alignment, split-edge rows, or selected action buttons in Inspector, Settings, Host, Welcome, and Dialogs (owned by Phase 3).
- Modifying pre-existing uncommitted files (`host_tab.rs`, `inspector.rs`, `settings.rs`, `welcome.rs`, `tests/tui_gallery_inspector_and_interaction.rs`).

## Decisions

### 1. Top Strip & Preview Dock Tight Caps (`src/tui/layout.rs`, `src/tui/chrome.rs`)
- **Top strip (`render_top_strip`):**
  - `1` focus pill: pass `capped_if_nerd = true` to `soft_pill_spans("1", fg, bg, true, true, icons)` when `prefix_w >= 3` (still width 3: `U+E0B6` + `1` + `U+E0B4` when Nerd Font ON, `" 1 "` when OFF).
  - Active `Settings` pill: pass `capped_if_nerd = app.settings.open` so open `Settings` (`bg = Color::Yellow`) renders tight rounded caps while closed `Settings` (`bg = Color::Reset`) stays plain text `" Settings "`.
  - Top-strip & bottom-header overflow badges (`ACTIVE`, `SWAP`, `PLACE`, `PREVIEW: ...`): already use `soft_pill_spans(..., true, badge_icons)` which now has tight `label + 2` width; keep uncapped `take_cols` fallback only when `avail < badge_w + 1`.
- **Fixed 22-col Mock selector (`compute_bottom_mock_and_ref_rects` & `render_bottom_header`):**
  - Full Mock layout keeps `full_mock_w = 22`:
    - `"Mock: "` (6 cols at `mock_x..mock_x + 6`)
    - `mock_prev_rect`: `x = mock_x + 6`, `width = 1` (`"‹"`)
    - `mock_badge_rect`: `x = prev.right()`, `width = 14` (`soft_pill_spans(&centered_12, Color::Black, Color::Yellow, true, true, badge_icons)` -> `<U+E0B6>` + 12-col centered scenario name + `<U+E0B4>` under Nerd Font ON; `" <12-col> "` under OFF)
    - `mock_next_rect`: `x = badge.right()`, `width = 1` (`"›"`)
  - Compact Mock layout (`!use_full_mock && mock_avail >= 3`):
    - `mock_prev_rect` width 1 (`"‹"`), `mock_badge_rect` width `badge_w = mock_avail.saturating_sub(2).min(14)`, `mock_next_rect` width 1 (`"›"`).
    - When `badge_w >= 4`, center/truncate scenario name into `inner_w = usize::from(badge_w - 2)` and render via `soft_pill_spans(..., Color::Black, Color::Yellow, true, true, badge_icons)` (exact width `badge_w`). When `badge_w < 4`, render uncapped `take_cols(name, usize::from(badge_w))` in `scenario_style`.
- **Reference toggle (`ref_toggle_rect`) & Preview toolbar buttons (`line_action_rects`):**
  - Strip embedded leading/trailing spaces from `ref_toggle_label` raw text (`"○ Title Ref"`, `"● Title Ref"`, `"● Title Ref (auto)"`, `"○ Bar Ref"`, `"● Bar Ref"`, compact `"●Ref"`/`"○Ref"`), keeping `ref_toggle_full_label` width identical via `soft_pill_width(raw, true, icons)` (`label + 2`). Render via `soft_pill_spans(raw, fg, bg, bold, true, badge_icons)` when `rect.width >= soft_pill_width(raw, true, badge_icons)`; ultra-narrow 2-col `"●R"`/`"○R"` renders uncapped `Span::styled`.
  - All `line_action_rects` (`+Line`, `-Line`, `Clone`, `Clear` and compact `+L`, `-L`, `Cl`, `X`) pass `capped_if_nerd = true` to `soft_pill_spans(..., badge_icons)` (width unchanged at `label + 2`).
- **Window Title strip (`render_title_bar`) & empty-line `PLACE @ slot N`:**
  - Widget chips with solid backgrounds (`Active`, `Swap`, `Place`, `selected`, and normal `DarkGray` chips) render via `soft_pill_spans(&raw_label, fg, bg, bold, true, icons)` (where `raw_label = format!("{}:{}", idx + 1, preview)` or `format!("{}:{} (hidden)", idx + 1, inst.widget_type)`), keeping exact `raw_label + 2` hit-span width! Hidden non-selected chips without solid fill (`bg = Reset`) stay plain text `" {}:{} (hidden) "`.
  - `PLACE @ N` (in `render_title_bar`) and `PLACE @ slot N` (in `render_bottom_preview`) render via `soft_pill_spans(..., Color::Black, Color::Green, true, true, icons)`.

### 2. Widget Gallery Tight Caps (`src/tui/gallery.rs`)
- `render_category_bar`: pass `capped_if_nerd = active` to `soft_pill_spans(&pill_label, fg, bg, bold, active, icons)` (inactive chips have `bg = Color::Reset`, so `capped_if_nerd = false`). Width stays `label + 2` so `category_rects` remain exact.
- `ACTIVE` tile border badge: replace `Span::styled(" ACTIVE ", ...)` with `soft_pill_spans("ACTIVE", Color::Black, Color::Green, true, true, icons)` (using `let icons = app.icons();`), keeping exact 8-col width.

### 3. Visual Color Picker Tight Caps (`src/tui/color_picker.rs`)
- `render_tab_strip`: pass `capped_if_nerd = active` to `soft_pill_spans(label, fg, bg, bold, active, icons)`. `tab_rects` width (`soft_pill_width`) is unchanged at `label + 2`.
- `render_swatches_body`: pass `icons: TuiIcons` into `render_swatches_body` from `render_color_picker`. For every swatch chip (both selected `Color::Cyan` and unselected `Color::DarkGray`):
  - When `icons.enabled && chip_w >= 4`: emit `[Span::styled(icons.pill_left, cap_style), Span::styled("\u{25cf}", dot_style), Span::styled(format!(" {short_name}"), text_style), Span::styled(icons.pill_right, cap_style)]`, where `cap_style = Style::default().fg(bg)`. Total display width is `1 + 1 + 1 + display_width(short_name) + 1 = display_width("● <short_name>") + 2`, identical to `" ● <short_name> "` under Nerd Font OFF!
  - When `!icons.enabled` or `chip_w < 4`: keep exact `" ● <short_name> "` rendering (zero BMP PUA glyphs).

### 4. Themes Browser Tight Caps & Right-Capped Rows (`src/tui/themes.rs`)
- `render_filter_row` & `render_scope_row`: pass `capped_if_nerd = active` to `soft_pill_spans` (only active `Color::Cyan` pills get caps; inactive `Color::Reset` tabs stay plain text). `filter_rects` and `scope_rects` widths remain identical (`label + 2`).
- Preset list rendering (`render_themes_pane`):
  - When `selected`: render `Paragraph::new(selected_row_line(line, row_rect.width, icons))` WITHOUT an outer `.style(Style::default().bg(Color::DarkGray))` so column `width - 1` keeps `Color::Reset` background behind `U+E0B4`, `lift_selected_row_contrast` lifts muted/dim tags cleanly, and explicit 5-dot swatch `use_theme_bg` backgrounds remain preserved.
  - When `!selected`: keep existing unselected/hovered styling unchanged.

## Risks / Trade-offs

- **Hit-testing `mock_prev_rect` / `mock_next_rect` at width 1:** Previously full-mode arrows were width 2 (`"‹ "` and `" ›"`). Tests that click `mock_prev_rect.x` or `click_rect_center(layout.mock_prev_rect)` still hit the exact 1-col `"‹"` / `"›"` cell cleanly; any unit test asserting `mock_prev_rect.width == 2` or `mock_badge_rect.width == 12` will be updated to `1` and `14`.
- **Swatch chip truncation at very narrow widths:** If `chip_w < display_width(" ● <short_name> ")` (clamped by `area.width`), guard with `chip_w >= display_width_plain(&chip_label)` before adding right cap so the right cap is never clipped off mid-label.
