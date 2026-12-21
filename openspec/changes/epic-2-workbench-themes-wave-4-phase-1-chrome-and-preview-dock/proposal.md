# Proposal

## Why

The Workbench TUI currently dedicates 3 top rows (`title_bar` at Row 0 + 2-row `top_strip` at Rows 1–2) before `[2]` Main Pane begins and prints debug breakpoint labels like `(Wide Split (3-col))` in pane borders. Collapsing the top header into a single `[1]` navigation row and consolidating `Mock: < Scenario >`, `[PREVIEW: ...]`, and the adaptive `Title:` preview row into `[4] Live Preview` reclaims 2 vertical rows while keeping `[1]`–`[4]` focus prefixes explicit.

## What Changes

- Refactor `src/tui/layout.rs` and `src/tui/chrome.rs`:
  - Replace the 3-row top header (`title_bar` + 2-row `top_strip`) with a 1-row `[1]` navigation bar (`top_strip`: `[1]`, tab pills for `Status Line`, `Window Title`, `Themes`, `Host: agy`, dirty indicator `*`, and right-aligned `[Settings]`), shifting the optional `F8` degraded banner up to Row 1 and reclaiming 2 vertical rows for `middle_area`.
  - Strip debug breakpoint suffixes (`(Wide Split (3-col))`, etc.) from `[2]` and `[3]` pane border titles while keeping `[1]`, `[2]`, `[3]`, `[4]` numeric prefixes across all four sections.
  - Consolidate preview controls inside `[4] Live Preview`: add clickable `Mock: < Scenario >` prev/next hit rects (`mock_prev_rect`, `mock_next_rect`, compacting cleanly on narrow/compact widths so header hit targets never overlap even at `40x12`), `[PREVIEW: ...]` / interaction badges, line actions, and an adaptive clickable `Title:` preview row (`title_preview_rect: Option<Rect>`) shown inside `[4]` when `height >= 16` or `active_tab == WorkbenchTab::WindowTitle` (auto-collapsing on tight viewports to keep `middle_area.height >= 3`).
- Update `src/tui/input.rs` and `src/tui/app.rs` for the new `Mock: < Scenario >` click hit-testing (`prev_mock_scenario` / `next_mock_scenario`) and `title_preview_rect` click/hover interaction.
- Update layout/chrome/shell/E2E tests (`src/tui/layout.rs`, `tests/tui_shell_and_layout.rs`, `tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_e2e_workbench.rs`) for the 1-row `[1]` header, clean pane titles, and consolidated `[4] Live Preview` geometry.

## Capabilities

### New Capabilities
- `tui-decluttered-chrome-and-theme-browser`: 1-row `[1]` top navigation bar, clean `[2]`/`[3]` pane titles, and consolidated `[4] Live Preview` dock with clickable `Mock: < Scenario >` and adaptive `Title:` row.

### Modified Capabilities
- `tui-shell-state-and-layout`: Update layout bands and chrome hit-test contracts from 3-row top header to 1-row `[1]` nav bar + consolidated `[4] Live Preview` dock.

## Impact

- **Parent Wave:** `openspec/changes/epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux/`
- **Depends on:** Waves 1–3 of `epic-2-workbench-themes` (already archived on `main`).
- **Consumed by:** `epic-2-workbench-themes-wave-4-phase-2-nerd-font-tui-and-settings` and `epic-2-workbench-themes-wave-4-phase-3-themes-browser-and-e2e`.
- **Files:** `src/tui/layout.rs`, `src/tui/chrome.rs`, `src/tui/input.rs`, `src/tui/app.rs`, `tests/tui_shell_and_layout.rs`, `tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_e2e_workbench.rs`.
