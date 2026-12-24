# Proposal

## Why

`[4] Live Preview` currently renders both the Window Title and Status Line rows whenever terminal height is `>= 16` across all tabs. Cleanly separating Status Line and Window Title previews by active tab—while offering a session-only `v` / clickable read-only Reference toggle and automatic Title Ref staging on `[Themes]` for title-affecting scopes—declutters each editing context without sacrificing full-setup visibility.

## What Changes

- **`src/tui/app.rs`**:
  - Add `pub show_preview_reference: bool` (session-only, default `false`) and `pub themes_auto_ref_suppressed: bool` (reset on tab switch or `ThemeApplyMode` change).
  - Add `PreviewDockMode` (`StatusLine { show_title_ref: bool, auto_ref: bool }` vs `WindowTitle { show_bar_ref: bool }`) and `WorkbenchApp::preview_dock_mode(&self)` (auto-revealing read-only Title Ref on `[Themes]` when staging a preset with a paired title under `LinesAndTitle` or `Full` scope unless manually suppressed).
  - Add `WorkbenchApp::toggle_preview_reference(&mut self)`.
- **`src/tui/layout.rs`**:
  - Update `WorkbenchLayout::compute_for_frame` to accept `PreviewDockMode` instead of raw `show_title_preview: bool`.
  - Add `pub ref_toggle_rect: Rect`, `pub ref_divider_rect: Option<Rect>`, and `pub ref_preview_rects: Vec<Rect>`.
  - On `WindowTitle` mode: emit `title_preview_rect` (interactive), empty `preview_line_rects`, empty `line_action_rects`, and optional dimmed `ref_divider_rect` + `ref_preview_rects` for status lines when `show_bar_ref` is true and height permits (`middle_area.height >= 3`).
  - On `StatusLine` mode: emit `preview_line_rects` (interactive), `line_action_rects`, `title_preview_rect: None`, and optional dimmed `ref_preview_rects` (1 row for `Ref Title`) + `ref_divider_rect` above `preview_line_rects` when `show_title_ref` is true and height permits.
  - Compact `bottom_header` cleanly across `>= 96`, `60..95`, and `40..59` columns so title, mock selector, ref toggle pill, badge, and line actions never overlap.
- **`src/tui/mod.rs`, `src/tui/chrome.rs`, `src/tui/input.rs`**:
  - Bind hotkey `v` (outside text capture) and mouse clicks on `layout.ref_toggle_rect` to `app.toggle_preview_reference()`.
  - Render `4 Live Preview (1/N)` vs `4 Title Preview`, clickable `○ Title Ref` / `● Title Ref` / `● Title Ref (auto)` / `○ Bar Ref` / `● Bar Ref` pill, hairline divider, and dimmed non-interactive `Ref Title │ ...` / `Ref Bar │ ...` rows (ensuring clicks/hovers on read-only reference rows never mutate selection or populate `title_bar_spans`).
  - Update footer legend to surface `v Toggle Ref`.
- **Tests (`src/tui/layout.rs`, `src/tui/chrome.rs`, `tests/tui_shell_and_layout.rs`, `tests/tui_e2e_workbench.rs`)**: Verify strict separation across tabs, `v` & click toggling, read-only click isolation, `[Themes]` auto-reveal/revert, and zero-overlap invariants across `40x12`..`160x45`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tui-decluttered-chrome-and-theme-browser`: Replace adaptive mixed `Title:` preview with strict tab separation, `v` / clickable read-only Reference toggle, and `[Themes]` auto-reveal.
- `tui-shell-state-and-layout`: Update `WorkbenchLayout` and `[4]` dock chrome for separated Status Line / Window Title modes, read-only reference geometry, and narrow-header compaction.

## Impact

- **Parent Wave:** `openspec/changes/epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui/`
- **Depends on:** `epic-3-ux-and-agents-wave-2-phase-1-rounded-chrome-primitives` (uses shared rounded header/pill/divider primitives).
- **Downstream consumers:** `epic-3-ux-and-agents-wave-2-phase-3-rounded-screens-and-modals` and Wave 3's Visual Color Picker modal.
