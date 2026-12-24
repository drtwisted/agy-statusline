# Spec Delta

## MODIFIED Requirements

### Requirement: Live Preview dock Mock cycle selector and adaptive Title row
The `[4] Live Preview` dock SHALL host clickable `Mock ‹ Scenario ›` controls, a session-only read-only Reference toggle (`v` or click), and tab-isolated previews: non-`Window Title` tabs SHALL show only Status Line rows and line actions by default, `Window Title` SHALL show only the clickable Title preview, and active Reference (or `[Themes]` auto-reveal on title-affecting scopes) SHALL render a dimmed read-only opposite preview while keeping `middle_area.height >= 3` at `40x12`.

#### Scenario: Clicking Mock cycle controls and adapting Title preview across viewport heights
- **WHEN** the user clicks `mock_next_rect` or `mock_prev_rect` inside `[4]` (or presses `m`/`M`), switches between `Status Line` and `Window Title` tabs, toggles read-only Reference via `v` or click, and renders at `160x45`, `80x24`, `40x16`, and `40x12`
- **THEN** `app.mock_scenario` advances or rewinds cleanly, `Status Line` shows only Status Line rows when Reference is off and adds a dimmed non-interactive `Ref Title` row when Reference is on, `Window Title` shows only the clickable Title preview when Reference is off and adds a dimmed non-interactive `Ref Bar` row when Reference is on, no `bottom_header` hit rects overlap, and `middle_area.height >= 3` holds across all sizes

#### Scenario: Auto-revealing read-only Title Ref on Themes for title-affecting scopes
- **WHEN** the user opens `[Themes]`, selects a preset with a paired window title under `Lines + Title` or `Full` scope, and later switches scope to `Lines Only` or switches tabs away from `[Themes]`
- **THEN** `[4] Live Preview` auto-reveals the dimmed read-only `Ref Title` row with an `(auto)` indicator during staging and automatically collapses it back to the user's manual Reference toggle state upon changing scope or leaving `[Themes]`

### Requirement: Centralized 1-cell BMP PUA TuiIcons table and Nerd Font TUI chrome
The `tui::icons` module SHALL expose `TuiIcons::for_nerd_font(bool)` providing strictly 1-cell BMP Private Use Area (`U+E000`–`U+F8FF`) glyphs for tabs, search, switches (`U+F205`/`U+F204`), check-circles (`U+F058`/`U+F10C`), pill caps (`U+E0B6`/`U+E0B4`), swatch dots, selection pointers, and host status badges when resolved Nerd Font mode is active, and standard UTF-8 rounded glyphs (`(─●)`/`(○─)`, `◉`/`○`, `◐`, `●`, `▸`, `⌕`) when inactive, keeping all mouse hit rects aligned in both modes.

#### Scenario: Verifying 1-cell width invariants, ASCII fallback determinism, and Nerd Font chrome rendering
- **WHEN** `TuiIcons::for_nerd_font(true)` and `TuiIcons::for_nerd_font(false)` are evaluated and the workbench renders under `NerdFontMode::Off` versus `NerdFontMode::On`
- **THEN** every Nerd Font icon in `TuiIcons::for_nerd_font(true)` has `display_width_plain == 1` and lies in the BMP PUA range (or standard geometric symbol range), `NerdFontMode::Off` renders deterministic UTF-8 rounded glyphs without Nerd Font PUA codepoints, `NerdFontMode::On` renders Nerd Font glyphs without border drift, and top-strip and bottom-header mouse hit rects match rendered widths in both modes
