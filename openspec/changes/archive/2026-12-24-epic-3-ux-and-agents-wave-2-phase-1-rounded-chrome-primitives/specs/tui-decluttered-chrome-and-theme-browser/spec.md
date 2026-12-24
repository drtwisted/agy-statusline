# Spec Delta

## MODIFIED Requirements

### Requirement: Centralized 1-cell BMP PUA TuiIcons table and Nerd Font TUI chrome
The `tui::icons` module SHALL expose `TuiIcons::for_nerd_font(bool)` providing strictly 1-cell BMP Private Use Area (`U+E000`–`U+F8FF`) glyphs for tabs, search, switches (`U+F205`/`U+F204`), check-circles (`U+F058`/`U+F10C`), pill caps (`U+E0B6`/`U+E0B4`), swatch dots, selection pointers, and host status badges when resolved Nerd Font mode is active, and standard UTF-8 rounded glyphs (`(─●)`/`(○─)`, `◉`/`○`, `◐`, `●`, `▸`, `⌕`) when inactive, keeping all mouse hit rects aligned in both modes.

#### Scenario: Verifying 1-cell width invariants, ASCII fallback determinism, and Nerd Font chrome rendering
- **WHEN** `TuiIcons::for_nerd_font(true)` and `TuiIcons::for_nerd_font(false)` are evaluated and the workbench renders under `NerdFontMode::Off` versus `NerdFontMode::On`
- **THEN** every Nerd Font icon in `TuiIcons::for_nerd_font(true)` has `display_width_plain == 1` and lies in the BMP PUA range (or standard geometric symbol range), `NerdFontMode::Off` renders deterministic UTF-8 rounded glyphs without Nerd Font PUA codepoints, `NerdFontMode::On` renders Nerd Font glyphs without border drift, and top-strip and bottom-header mouse hit rects match rendered widths in both modes
