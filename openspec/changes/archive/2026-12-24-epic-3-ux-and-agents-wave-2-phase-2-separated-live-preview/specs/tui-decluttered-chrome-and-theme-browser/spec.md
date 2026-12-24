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
