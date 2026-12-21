# Spec Delta

## ADDED Requirements

### Requirement: Centralized 1-cell BMP PUA TuiIcons table and Nerd Font TUI chrome
The `tui::icons` module SHALL expose `TuiIcons::for_nerd_font(bool)` providing strictly 1-cell BMP Private Use Area (`U+E000`–`U+F8FF`) icons for tabs, search, checkboxes, color swatches, selection pointers, and host status badges when resolved Nerd Font mode is active (`WorkbenchApp::resolved_nerd_font()`), and plain ASCII fallbacks when inactive, while keeping top-bar tab and `[Settings]` hit rects aligned in both modes.

#### Scenario: Verifying 1-cell width invariants, ASCII fallback determinism, and Nerd Font chrome rendering
- **WHEN** `TuiIcons::for_nerd_font(true)` and `TuiIcons::for_nerd_font(false)` are evaluated and the workbench renders under `NerdFontMode::Off` / `RenderOptions::default()` versus `NerdFontMode::On`
- **THEN** every Nerd Font glyph in `TuiIcons::for_nerd_font(true)` has `display_width_plain == 1` and lies in the BMP PUA range (or `U+25CF` for swatch dot), default headless rendering stays strictly ASCII, `NerdFontMode::On` renders Nerd Font icons across tabs/search/checkboxes/host badges without border drift, and top-strip mouse hit rects match rendered tab and `[Settings]` widths in both modes
