# Design

## Context

See `proposal.md` and parent wave `openspec/changes/epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux/design.md` (Decisions 1 and 4).

`src/tui/layout.rs` currently allocates `title_bar` (Row 0) + 2-row `top_strip` (Rows 1–2) before `middle_area` (Row 3), and `src/tui/chrome.rs` appends `layout.mode.label()` (e.g., `(Wide Split (3-col))`) to `[2]` Main Pane borders. Phase 1 collapses top chrome to 1 row (`[1]`) and consolidates `Mock: < Scenario >`, `[PREVIEW: ...]`, and the adaptive `Title:` preview row inside `[4] Live Preview`.

## Goals / Non-Goals

**Goals:**
- Collapse top chrome to a single Row 0 `top_strip` (`height = 1`) hosting `[1]`, tabs, dirty indicator `*`, and right-aligned `[Settings]`.
- Remove debug breakpoint suffixes from `[2]`/`[3]` pane border titles while preserving `[1]`–`[4]` prefixes.
- Consolidate clickable `Mock: < Scenario >` (`mock_prev_rect`, `mock_next_rect`), `[PREVIEW: ...]` / interaction badge, line actions, adaptive `Title:` preview row (`title_preview_rect`), and status lines inside `[4] Live Preview` with zero overlapping hit targets across all viewports (`160x45`..`40x12`).
- Keep `Title:` click/hover interaction (`src/tui/interaction.rs`) working whenever `title_preview_rect` is `Some(...)`.

**Non-Goals:**
- Nerd Font TUI icons (`src/tui/icons.rs`) or Settings/Welcome `nerd_font`/`use_theme_bg` controls (deferred to Phase 2).
- `[Themes]` 3-kind filter tabs, swatches, or live `Theme BG` toggle (deferred to Phase 3).

## Decisions

### Decision 1: `WorkbenchLayout` Geometry & Adaptive `title_preview_rect`
- **Choice:**
  - Replace `title_bar`, `top_strip_row1`, `top_strip_row2`, and `mock_rects` with:
    - `top_strip: Rect` (`y = area.y, height = 1`)
    - `tab_rects: Vec<(WorkbenchTab, Rect)>` and `settings_button_rect: Rect` inside `top_strip`
    - `title_preview_rect: Option<Rect>` inside `preview_inner` (Row 0 of `preview_inner` when shown; `preview_line_rects` occupy the rows immediately below it!)
    - `mock_prev_rect: Rect` and `mock_next_rect: Rect` (plus `mock_badge_rect: Rect`) inside `bottom_header`
    - `hit_test_mock_delta(&self, col: u16, row: u16) -> Option<isize>` returning `Some(-1)` on `mock_prev_rect` and `Some(1)` on `mock_next_rect` (or `Some(1)` on the scenario name if clicked directly).
  - Keep `WorkbenchLayout::compute(area, is_degraded, inspector_overlay_open, status_line_count)` defaulting `show_title_preview` to `area.height >= 16`, and add `WorkbenchLayout::compute_with_title(area, is_degraded, inspector_overlay_open, status_line_count, show_title_preview: bool)` called by `src/tui/mod.rs` and `src/tui/chrome.rs` with `show_title_preview = area.height >= 16 || app.active_tab == WorkbenchTab::WindowTitle`.
  - Budget math inside `compute_with_title`:
    - `work_y = area.y + 1 + u16::from(is_degraded)` (reclaims 2 rows vs. old `area.y + 3`!)
    - `work_h = footer.y.saturating_sub(work_y)`
    - `max_bottom_h = work_h.saturating_sub(3).max(3)` (guarantees `middle_area.height >= 3`!)
    - `title_row_h`: `1` if `show_title_preview && max_bottom_h >= 4` else `0` (so at `40x12` with `work_h = 10`, even on `Window Title` tab `max_bottom_h = 7 >= 4` fits title + lines, while on `Status Line` at `40x12` `show_title_preview = false` -> `title_row_h = 0`!).
    - `bottom_h = (2 + title_row_h + desired_lines).min(max_bottom_h).max(3)`.
    - When `title_row_h == 1 && preview_inner.height >= 2`, `title_preview_rect = Some(first row of preview_inner)` and `preview_line_rects` start at `preview_inner.y + 1`. Otherwise `title_preview_rect = None` and all rows of `preview_inner` hold `preview_line_rects`.
- **Rationale:** Guarantees zero overlap, preserves `middle_area.height >= 3` even at `40x12` with `is_degraded = true`, and keeps `app.title_bar_spans` interactive whenever `Title:` is shown.

### Decision 2: Non-Overlapping `bottom_header` Budget Across Widths (`40..160+`)
- **Choice:** Compute `bottom_header` rects in `layout.rs` deterministically from left (`[4]` title -> `Mock: < Scenario >` -> optional badge) and right (line action buttons):
  - Right-side line action buttons: when `header.width >= 76`, render full `[+Line] [-Line] [Clone] [Clear]` (`31` cols); when `header.width < 76`, render compact `[+L] [-L] [Cl] [X]` (`18` cols) so `[4]` title and `<Mock>` have ample breathing room down to `width == 40` with zero overlap!
  - Left-side title: `"─[4] Live Preview (1/1) "` when remaining space fits both full title and full `Mock: < Scenario >`, else `"─[4] "` (`5` cols).
  - Mock selector (`mock_prev_rect`, `mock_next_rect`): placed immediately after the title and strictly left of `first_btn_x`! Render `"Mock: < Working >"` when budget `>= 22`, or `"<Working>"` when tighter (`mock_prev_rect` covers `<`, `mock_next_rect` covers `>` and scenario label right half), clamping strictly to `[title_end_x, first_btn_x)` so `mock_prev_rect`, `mock_next_rect`, and every `line_action_rects` entry are guaranteed non-overlapping at every width `>= 40`.
  - `[PREVIEW: ...]` / interaction badge: rendered in any remaining gap between `mock_next_rect.right()` and `first_btn_x` (and on ultra-narrow widths `< 56` where `bottom_header` has no space for `[PREVIEW: ...]`, fall back to placing the badge cleanly on `top_strip` before `[Settings]` if space exists, so `[PREVIEW: <name>]` remains visible in `[Themes]` even on `60x20`!).
- **Rationale:** Satisfies strict non-overlap invariants across `160x45`, `120x35`, `80x24`, `60x20`, and `40x12` without losing any interactive button or `[PREVIEW: ...]` feedback.

### Decision 3: Interaction & Input Routing Updates
- **Choice:**
  - In `src/tui/input.rs`: replace `layout.hit_test_mock(col, row)` with `layout.hit_test_mock_delta(col, row)` calling `app.prev_mock_scenario()` on `-1` and `app.next_mock_scenario()` on `+1`.
  - In `src/tui/interaction.rs`: gate title-bar hit testing on `if let Some(title_rect) = layout.title_preview_rect` instead of unconditional `layout.title_bar`, and clear `app.title_bar_spans` when `title_preview_rect` is `None`.
- **Rationale:** Keeps click-to-inspect and swap/place on `Title:` spans working identically inside `[4]` while safely becoming a no-op when the adaptive `Title:` row is collapsed.

## Risks / Trade-offs

- **[Tests asserting old `layout.title_bar`, `layout.mock_rects`, or `"Wide Split (3-col)"` text]** → Update `src/tui/layout.rs`, `tests/tui_shell_and_layout.rs`, and `tests/tui_e2e_workbench.rs` in the same phase to assert the new 1-row `top_strip`, clean `[2]` titles, `mock_prev_rect`/`mock_next_rect`, and adaptive `title_preview_rect`.
