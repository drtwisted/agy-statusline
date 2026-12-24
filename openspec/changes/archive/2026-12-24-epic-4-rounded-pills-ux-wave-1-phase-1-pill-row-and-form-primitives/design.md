# Design

## Context

See `proposal.md` for motivation and parent Wave 1 `openspec/changes/epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights/design.md` (`D-001`..`D-005`) for full cross-screen rationale.

`src/tui/style.rs` currently provides `rounded_block`, `soft_pill_spans`, `soft_pill_width`, `action_pill_span`, `semantic_switch_spans`, `semantic_check_circle_span`, `semantic_tri_bool_span`, `lift_selected_row_contrast` (already present in the working tree), `section_divider_line`, and `stepper_text`. Currently `soft_pill_spans` wraps `" <label> "` in `U+E0B6`/`U+E0B4`, inflating capped width to `label + 4` instead of `label + 2`.

Changing `soft_pill_spans`/`soft_pill_width` to tight `label + 2` caps immediately affects top-strip tab layout and rendering in `src/tui/chrome.rs` (where inactive Nerd Font tabs currently add dummy outer `Span::raw(" ")` padding to match `+4`) as well as width assertions in `src/tui/layout.rs` and `tests/tui_shell_and_layout.rs`. Keeping those minimal call-site/test adjustments in Phase 1 ensures `cargo test` stays 100% green at the phase boundary while Phases 2 and 3 handle the broader screen rollouts.

## Goals / Non-Goals

**Goals:**
- Implement tight `label + 2` `soft_pill_spans`, `soft_pill_spans_on_bg`, and `soft_pill_width` in `src/tui/style.rs`.
- Implement `selected_action_pill_spans` and `action_button_slot_spans` in `src/tui/style.rs`.
- Implement span-aware column clipping/padding helpers plus `selected_row_line` and `split_form_row_line` in `src/tui/style.rs`.
- Keep all existing workspace tests green after tightening `soft_pill_width` (`src/tui/chrome.rs`, `src/tui/layout.rs` unit test, `tests/tui_shell_and_layout.rs`).
- Cover every new/updated primitive with thorough unit tests in `src/tui/style.rs`.

**Non-Goals:**
- Migrating `Mock`/`Ref`/toolbar buttons, Gallery, Color Picker, Themes, or Window Title strip (Phase 2).
- Migrating Inspector, Settings, Host, Welcome, or Dialog rows/buttons (Phase 3).
- Modifying pre-existing uncommitted `lift_selected_row_contrast` caller files (`host_tab.rs`, `inspector.rs`, `settings.rs`, `welcome.rs`, `tests/tui_gallery_inspector_and_interaction.rs`).

## Decisions

### 1. Tight `soft_pill_spans_on_bg` & Width Parity
- `soft_pill_spans_on_bg(label: &str, fg: Color, bg: Color, bold: bool, capped_if_nerd: bool, cap_bg: Option<Color>, icons: TuiIcons) -> Vec<Span<'static>>`:
  - `body_style = Style::default().fg(fg).bg(bg)` (+ `Modifier::BOLD` if `bold`).
  - When `capped_if_nerd && icons.enabled`:
    - `cap_style = Style::default().fg(bg)`, plus `.bg(cbg)` when `let Some(cbg) = cap_bg`.
    - Returns `[Span::styled(icons.pill_left, cap_style), Span::styled(label.to_owned(), body_style), Span::styled(icons.pill_right, cap_style)]`.
  - Otherwise:
    - Returns `[Span::styled(format!(" {label} "), body_style)]`.
- `soft_pill_spans` delegates directly to `soft_pill_spans_on_bg(..., None, icons)`.
- `soft_pill_width(label: &str, _capped_if_nerd: bool, _icons: TuiIcons) -> u16` returns `u16::try_from(display_width_plain(label).saturating_add(2)).unwrap_or(u16::MAX)`.
- **Why:** Guarantees exact `label + 2` parity across Nerd Font ON/OFF and prevents dark terminal-default notches around nested pills inside `Color::DarkGray` selected rows.

### 2. Selected Action Button Primitives
- `selected_action_pill_spans(label: &str, fg: Color, bg: Color, cap_bg: Option<Color>, icons: TuiIcons) -> Vec<Span<'static>>`:
  - Delegates to `soft_pill_spans_on_bg(label, fg, bg, true, true, cap_bg, icons)`.
- `action_button_slot_spans(label: &str, selected: bool, fg: Color, unselected_bold: bool, selected_fg: Color, selected_bg: Color, cap_bg: Option<Color>, fixed_slot: bool, icons: TuiIcons) -> Vec<Span<'static>>`:
  - If `!selected`: `vec![action_pill_span(label, fg, unselected_bold)]` (width `label_w + 4`).
  - If `selected && fixed_slot`: surrounds `selected_action_pill_spans(...)` with `Span::styled(" ", pad_style)` on left and right (`pad_style = cap_bg.map_or_else(Style::default, |c| Style::default().bg(c))`) so total width stays `label_w + 4`, matching unselected `( <label> )` with zero horizontal shift in modal button bars.
  - If `selected && !fixed_slot`: returns `selected_action_pill_spans(...)` directly (compact `label_w + 2` width for list action rows).
- **Alternatives considered:** Omitting `unselected_bold` (rejected because `ImportExport` / `Inspector` / `Host` / `Welcome` use bold unselected action pills while `QuitGuard` / `CorruptOverwrite` use non-bold unselected pills).

### 3. Span-Aware Width Truncation & `selected_row_line`
- Add internal helpers `spans_display_width(&[Span<'_>]) -> usize` and `clip_spans_to_width(spans: Vec<Span<'static>>, max_width: usize) -> (Vec<Span<'static>>, usize)` built on `display_width_plain` and `truncate_to_width` so multi-span lines preserve styles when clipped on narrow viewports.
- `selected_row_line(mut line: Line<'static>, width: u16, icons: TuiIcons) -> Line<'static>`:
  - Returns `Line::default()` when `width == 0`.
  - Runs `lift_selected_row_contrast(&mut line)`.
  - For every span in `line.spans`, if `span.style.bg` is `None` or `Some(Color::Reset)`, sets `.bg(Color::DarkGray)`; leaves explicit non-`Reset` backgrounds (such as nested color chips, theme swatches, or nested capped pills) intact.
  - Computes `content_w = if icons.enabled && width >= 2 { usize::from(width - 1) } else { usize::from(width) }`.
  - Clips spans to `content_w` via `clip_spans_to_width`, pads any remaining columns up to `content_w` with `Span::styled(" ".repeat(pad), Style::default().bg(Color::DarkGray))`.
  - When `icons.enabled && width >= 2`, appends `Span::styled(icons.pill_right, Style::default().fg(Color::DarkGray))` (`bg = None`/`Reset`) at column `width - 1`.
- **Why:** Callers render `Paragraph::new(selected_row_line(line, row_rect.width, icons))` without an outer `bg(Color::DarkGray)` style, keeping column `width - 1` cleanly transparent behind `U+E0B4`.

### 4. `split_form_row_line` & Zero-Jitter Right Edge
- `split_form_row_line(prefix: &str, label: &str, label_style: Style, control_spans: Vec<Span<'static>>, width: u16, selected: bool, icons: TuiIcons) -> (Line<'static>, u16)`:
  - Computes `content_w = if icons.enabled && width >= 2 { usize::from(width - 1) } else { usize::from(width) }` identically for unselected and selected rows (1-col right gutter under Nerd Font ON so controls never jump left/right when selection moves).
  - Strips a single trailing `:` from `label` via `label.strip_suffix(':').unwrap_or(label)` (preserving internal colons if any).
  - Measures `control_w = spans_display_width(&control_spans)`.
  - If `control_w >= content_w`: clips `control_spans` to `content_w` and returns `(Line::from(clipped_controls), 0)`.
  - Computes `control_start = content_w - control_w`.
  - Computes left budget `max_left = if control_w > 0 { control_start.saturating_sub(1) } else { content_w }` (reserving at least 1 space separator between label and control when room exists).
  - Builds left spans from `prefix` + stripped `label` (clipped via `truncate_to_width` if `prefix_w + label_w > max_left`; if `prefix_w >= max_left`, clips `prefix` alone).
  - Computes `gap = control_start.saturating_sub(left_w)`:
    - If `!selected && gap >= 3`: appends `" "`, `"·".repeat(gap - 2)` styled with `Style::default().fg(Color::DarkGray).add_modifier(Modifier::DIM)`, and `" "`.
    - Else if `gap > 0`: appends `" ".repeat(gap)`.
  - Appends `control_spans` and returns `(Line::from(spans), u16::try_from(control_start).unwrap_or(u16::MAX))`.
- **Why:** Unifies switches, steppers, tri-state indicators, text fields, color swatch rows, and right-aligned checklists with exact `control_start_col` math for downstream mouse hit-testing (`( × )` clear rects and stepper midpoints).

### 5. Minimal Tight-Pill Compatibility Updates for Green Full Suite
- `src/tui/chrome.rs`: remove the `else if layout.show_tab_icons` dummy outer `Span::raw(" ")` branch on inactive top-strip tabs so inactive tabs render `" {tab_label} "` inside the exact tight `label_w + 2` tab rect without clipping.
- `src/tui/layout.rs`: update `nerd_font_top_strip_hit_rects_expand_without_overlap_and_collapse_below_84_cols` assertion from `ar.width + 4` to `ar.width + 2`.
- `tests/tui_shell_and_layout.rs`: update `nerd_font_top_bar_tab_and_settings_hit_rects_align_with_rendered_icons` assertion from `"{} {}Status Line {}"` to `"{}{}Status Line{}"`.

## Risks / Trade-offs

- **Wide/Unicode glyphs in `clip_spans_to_width`:** Truncating mid-span could split wide graphemes if done by bytes -> Mitigation: use existing `crate::render::truncate_to_width`, which already operates on terminal display width cleanly.
- **Unselected vs selected width when `width == 1` under Nerd Font ON:** `width >= 2` guard ensures `content_w` never becomes `0` on 1-column degenerates, degrading gracefully to full-width highlight without panics.
