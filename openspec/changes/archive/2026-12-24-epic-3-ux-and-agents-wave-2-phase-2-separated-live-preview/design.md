# Design

## Context

See `proposal.md` and parent wave design (`openspec/changes/epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui/design.md`). Phase 1 landed `src/tui/style.rs` and the UTF-8 rounded `TuiIcons`. Phase 2 cleanly separates Status Line and Window Title previews in `[4] Live Preview` by active tab, wires the session-only `v` / clickable read-only Reference toggle and `[Themes]` auto-reveal, and guarantees zero-overlap `bottom_header` compaction down to `40x12`.

## Goals / Non-Goals

**Goals:**
- Isolate `[4] Live Preview` strictly by active tab: `StatusLine` mode (on `Status Line`, `Themes`, `Host`) renders only live status lines + line actions by default; `WindowTitle` mode (on `Window Title`) renders only the clickable Title preview and omits status lines and line actions by default.
- Provide a session-only read-only Reference toggle (`show_preview_reference: bool`, default `false`, hotkey `v` outside text capture + clickable `ref_toggle_rect` in `bottom_header`) plus `[Themes]` auto-reveal (`themes_auto_ref_suppressed: bool`) when staging a preset with a paired title under `LinesAndTitle` or `Full` scope.
- Render read-only Reference rows (`Ref Title │ ...` / `Ref Bar │ ...`) dimmed and separated by a hairline `─` divider (`ref_divider_rect`), strictly non-interactive (never populating `title_bar_spans` or accepting bar/title widget click/hover placement).
- Keep `middle_area.height >= 3` and zero overlapping rects across `40x12`, `60x20`, `80x24`, `120x35`, and `160x45`.

**Non-Goals:**
- Migrating Gallery cards, Inspector rows, Themes rows, Host rows, Settings, Welcome, or Dialogs to rounded borders/pills/switches (owned by Phase 3).
- Persisting `show_preview_reference` in `_local.workbench`.

## Decisions

### 1. `PreviewDockMode` and `[Themes]` auto-reveal state (`src/tui/app.rs`)
- Add enum:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq)]
  pub enum PreviewDockMode {
      StatusLine { show_title_ref: bool, auto_ref: bool },
      WindowTitle { show_bar_ref: bool },
  }
  ```
- On `WorkbenchApp`:
  - `pub show_preview_reference: bool` (default `false`)
  - `pub themes_auto_ref_suppressed: bool` (default `false`; reset to `false` inside `set_tab` when changing tabs and inside `themes.rs` whenever `apply_mode` changes).
  - `pub fn preview_dock_mode(&self) -> PreviewDockMode`:
    - If `self.active_tab == WorkbenchTab::WindowTitle`: `PreviewDockMode::WindowTitle { show_bar_ref: self.show_preview_reference }`.
    - Else: check `auto_eligible = self.active_tab == WorkbenchTab::Themes && !self.themes_auto_ref_suppressed && matches!(self.themes.apply_mode, ThemeApplyMode::LinesAndTitle | ThemeApplyMode::Full) && self.staged_theme_affects_title()`.
      - `staged_theme_affects_title`: returns `true` when `self.themes.catalog.presets.get(self.themes.selected_preset)` has `preset.title.is_some()` (a paired title!).
      - Return `PreviewDockMode::StatusLine { show_title_ref: self.show_preview_reference || auto_eligible, auto_ref: !self.show_preview_reference && auto_eligible }`.
  - `pub fn toggle_preview_reference(&mut self)`:
    - If currently in `StatusLine { auto_ref: true, .. }`: set `self.themes_auto_ref_suppressed = true` (explicitly collapses the auto-revealed Ref!).
    - Else: toggle `self.show_preview_reference = !self.show_preview_reference` and reset `self.themes_auto_ref_suppressed = false`.

### 2. Separated geometry & non-overlapping `bottom_header` compaction (`src/tui/layout.rs`)
- Add `pub preview_mode: PreviewDockMode`, `pub ref_toggle_rect: Rect`, `pub ref_divider_rect: Option<Rect>`, `pub ref_preview_rects: Vec<Rect>` to `WorkbenchLayout`.
- Keep `WorkbenchLayout::compute(area, is_degraded, inspector_overlay_open, status_line_count)` delegating to `compute_for_frame(..., PreviewDockMode::StatusLine { show_title_ref: false, auto_ref: false }, false)`.
- `compute_for_frame` bottom height allocation:
  - `max_bottom_h = work_h.saturating_sub(3).max(3)` (guarantees `middle_area.height >= 3`).
  - `StatusLine { show_title_ref, .. }`:
    - `can_show_ref = show_title_ref && max_bottom_h >= 5`.
    - `ref_rows = if can_show_ref { 2 } else { 0 }`; `desired_lines = status_line_count.max(1)`.
    - `bottom_h = (2 + ref_rows + desired_lines).min(max_bottom_h).max(3)`.
    - Inside `preview_inner`: if `can_show_ref && preview_inner.height >= 3`, `ref_preview_rects = vec![row 0]`, `ref_divider_rect = Some(row 1)`, `preview_line_rects = rows 2..height`; else `preview_line_rects = rows 0..height`. `title_preview_rect = None`.
    - `line_action_rects = compute_line_action_rects(bottom_header)`.
  - `WindowTitle { show_bar_ref }`:
    - `can_show_ref = show_bar_ref && max_bottom_h >= 5`.
    - `desired_ref_rows = if can_show_ref { 1 + status_line_count.max(1) } else { 0 }`.
    - `bottom_h = (2 + 1 + desired_ref_rows).min(max_bottom_h).max(3)`.
    - Inside `preview_inner`: `title_preview_rect = (preview_inner.height >= 1).then(|| row 0)`; if `can_show_ref && preview_inner.height >= 3`, `ref_divider_rect = Some(row 1)`, `ref_preview_rects = rows 2..height`; `preview_line_rects = vec![]`; `line_action_rects = vec![]`.
- `bottom_header` compaction (strictly non-overlapping between `left_x = header.x + 1` and `first_btn_x`):
  - Compute `mock_prev_rect`, `mock_badge_rect`, `mock_next_rect`, and `ref_toggle_rect` sequentially with explicit width checks:
    - Ref pill labels:
      - Wide (`avail_after_mock >= full_w + 1`): `"○ Title Ref"` / `"● Title Ref"` / `"● Title Ref (auto)"` / `"○ Bar Ref"` / `"● Bar Ref"`
      - Medium (`avail_after_mock >= med_w + 1`): `"○Ref"` / `"●Ref"`
      - Narrow (`avail_after_mock >= 3`): `"○R"` / `"●R"`
    - At `40` cols on `StatusLine` mode (`first_btn_x` reserves 18 cols for compact `+L -L Cl X` + 1 right border = 19, leaving ~20 cols): allocate `title` (`4` cols `"─[4]"`), compact mock (`<Working>` or `<W>`), and `○R` (`2` cols) with zero overlap!

### 3. Rendering & interaction isolation (`src/tui/chrome.rs`, `src/tui/input.rs`, `src/tui/mod.rs`)
- `render_workbench_frame` passes `app.preview_dock_mode()` to `WorkbenchLayout::compute_for_frame`.
- `render_bottom_preview`:
  - Renders `4 Title Preview` in `WindowTitle` mode vs `4 Live Preview (1/N)` in `StatusLine` mode, using `rounded_block_plain` (`BorderType::Rounded`) for `[4]`.
  - Renders clickable `ref_toggle_rect` pill (green/bold when active, dim/gray when off; yellow/cyan tint when `auto_ref`).
  - Renders `ref_divider_rect` as dimmed `─` repeating across width.
  - Renders `ref_preview_rects` as dimmed non-interactive `Ref Title │ <plain title>` (in `StatusLine` mode) or `Ref Bar │ <plain/dimmed status line>` (in `WindowTitle` mode) WITHOUT calling `render_title_bar` or populating `app.title_bar_spans`.
- `src/tui/input.rs`:
  - Global hotkey `KeyCode::Char('v')` (outside text capture) -> `app.toggle_preview_reference()`.
  - Left-click on `layout.ref_toggle_rect` -> `app.toggle_preview_reference()`.
  - Left-click / hover on `layout.ref_preview_rects` or `layout.ref_divider_rect` -> ignored (no-op, never mutates selection or triggers placement/swap!).
  - Update footer string to include `v Toggle Ref`.

## Risks / Trade-offs

- **Existing tests expecting `title_preview_rect.is_some()` on `StatusLine` at `height >= 16` or clicking `Title:` bar while on `StatusLine` tab** -> Audit `src/tui/layout.rs`, `src/tui/chrome.rs`, `tests/tui_shell_and_layout.rs`, `tests/tui_gallery_inspector_and_interaction.rs`, and `tests/tui_e2e_workbench.rs` and update tests for the new separated contract (switching to `WindowTitle` tab for clickable Title bar interactions, and testing `v` / `ref_toggle_rect` for read-only Reference rows).
- **Tight 40-col header layout** -> Explicit unit test at `40x12`, `60x20`, `80x24`, `120x35`, `160x45` asserting pairwise non-overlap across `bottom_header_title_rect`, `mock_prev_rect`, `mock_badge_rect`, `mock_next_rect`, `ref_toggle_rect`, and all `line_action_rects`.
