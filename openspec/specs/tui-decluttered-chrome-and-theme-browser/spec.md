# tui-decluttered-chrome-and-theme-browser Specification

## Purpose

Defines the Phase 1 decluttered TUI layout and chrome contract: single-row `[1]` top navigation bar, breakpoint-free `[2]`/`[3]` pane titles preserving `[1]`–`[4]` focus prefixes, and consolidated `[4] Live Preview` dock hosting clickable `Mock: < Scenario >` cycling and the adaptive `Title:` preview row.

## Requirements

### Requirement: Single-row top navigation bar and breakpoint-free pane borders
`WorkbenchLayout` and `render_chrome` SHALL allocate Row 0 exclusively to a 1-row `[1]` navigation strip (`[1]`, `Status Line`, `Window Title`, `Themes`, `Host: agy`, dirty indicator `*`, and right-aligned `[Settings]`), shift any optional `F8` degraded banner to Row 1, preserve `[1]`–`[4]` section prefixes, and strip debug breakpoint suffixes (`(Wide Split (3-col))`, etc.) from `[2]` and `[3]` pane borders.

#### Scenario: Verifying 1-row top header, reclaimed workspace rows, and clean pane titles
- **WHEN** `WorkbenchLayout::compute` and `render_workbench_frame` run at `160x45`, `120x35`, `80x24`, `60x20`, and `40x12`
- **THEN** `layout.top_strip` occupies `y == 0, height == 1`, `middle_area` starts at `y == 1` (or `y == 2` with degraded banner), `[1]`–`[4]` prefixes appear on all four sections, and `[2]`/`[3]` titles omit breakpoint debug labels

### Requirement: Live Preview dock Mock cycle selector and adaptive Title row
The `[4] Live Preview` dock SHALL embed clickable `Mock: < Scenario >` prev/next hit targets (`mock_prev_rect`, `mock_next_rect`, compacting cleanly without overlap), `[PREVIEW: ...]` / interaction badges, line actions (`+Line`, `-Line`, `Clone`, `Clear`), live status lines, and an adaptive clickable `Title:` preview row (`title_preview_rect`) shown when `height >= 16` or `Window Title` is active and collapsed on tighter viewports so `middle_area.height >= 3` holds at `40x12`.

#### Scenario: Clicking Mock cycle controls and adapting Title preview across viewport heights
- **WHEN** the user clicks `mock_next_rect` or `mock_prev_rect` inside `[4]` (or presses `m`/`M`) and renders at `160x45`, `80x24`, `40x16`, and `40x12`
- **THEN** `app.mock_scenario` advances or rewinds cleanly, `title_preview_rect` is `Some(...)` at `height >= 16` (with clickable `app.title_bar_spans`) and `None` at `40x12` on non-`Window Title` tabs, no `bottom_header` hit rects overlap, and `middle_area.height >= 3` holds across all sizes

### Requirement: Centralized 1-cell BMP PUA TuiIcons table and Nerd Font TUI chrome
The `tui::icons` module SHALL expose `TuiIcons::for_nerd_font(bool)` providing strictly 1-cell BMP Private Use Area (`U+E000`–`U+F8FF`) icons for tabs, search, checkboxes, color swatches, selection pointers, and host status badges when resolved Nerd Font mode is active (`WorkbenchApp::resolved_nerd_font()`), and plain ASCII fallbacks when inactive, while keeping top-bar tab and `[Settings]` hit rects aligned in both modes.

#### Scenario: Verifying 1-cell width invariants, ASCII fallback determinism, and Nerd Font chrome rendering
- **WHEN** `TuiIcons::for_nerd_font(true)` and `TuiIcons::for_nerd_font(false)` are evaluated and the workbench renders under `NerdFontMode::Off` / `RenderOptions::default()` versus `NerdFontMode::On`
- **THEN** every Nerd Font glyph in `TuiIcons::for_nerd_font(true)` has `display_width_plain == 1` and lies in the BMP PUA range (or `U+25CF` for swatch dot), default headless rendering stays strictly ASCII, `NerdFontMode::On` renders Nerd Font icons across tabs/search/checkboxes/host badges without border drift, and top-strip mouse hit rects match rendered tab and `[Settings]` widths in both modes
