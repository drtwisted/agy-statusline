# Spec Delta

## MODIFIED Requirements

### Requirement: Single-row top navigation bar and breakpoint-free pane borders
`WorkbenchLayout` and `render_chrome` SHALL allocate Row 0 to a 1-row `1` navigation strip (`1` focus pill, tabs `Status Line`, `Window Title`, `Themes`, `Host: agy`, dirty `•`, optional overflow badge, and right-aligned `Settings`), using tight `label + 2` rounded caps on solid-fill pills under Nerd Font ON (omitting dummy outer spaces on inactive tabs) while keeping all hit rects aligned across `160x45` down to `40x12`.

#### Scenario: Verifying 1-row top header, reclaimed workspace rows, and clean pane titles
- **WHEN** `WorkbenchLayout::compute_for_frame` and `render_chrome` run at `160x45`, `120x35`, `80x24`, `60x20`, and `40x12` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** `layout.top_strip` occupies `y == 0, height == 1`, `middle_area` starts at `y == 1` (or `y == 2` with degraded banner), `1`–`4` focus prefixes appear on all four sections, `2`/`3` titles omit breakpoint debug labels, and solid-fill pills render tight `U+E0B6`/`U+E0B4` caps with zero inner spaces when Nerd Font is ON and aligned hit rects in both modes

### Requirement: Live Preview dock Mock cycle selector and adaptive Title row
The `4 Live Preview` dock SHALL host a fixed 22-col full Mock selector (`"Mock: "` + `"‹"` + tight-capped 14-col centered scenario badge + `"›"`), a tight-capped clickable Reference toggle (`Title Ref` / `Bar Ref`, omitting caps only when compact width `< label + 2`), tight-capped line action buttons (`+Line`, `-Line`, `Clone`, `Clear` and compact forms), and tab-isolated previews while keeping `middle_area.height >= 3` at `40x12`.

#### Scenario: Clicking Mock cycle controls and adapting Title preview across viewport heights
- **WHEN** the user clicks `mock_next_rect` or `mock_prev_rect` inside `4` (or presses `m`/`M`), switches between `Status Line` and `Window Title` tabs, toggles read-only Reference via `v` or click, and renders at `160x45`, `80x24`, `40x16`, and `40x12` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** `app.mock_scenario` advances or rewinds cleanly with `"High Context"` and `"Tool Confirm"` fitting inside the fixed 14-col tight-capped Mock badge without shifting adjacent arrows or Reference toggle, Reference and line action pills render tight rounded caps when width >= `label + 2` (omitting caps cleanly on 2-col `●R`/`○R`), tab previews remain isolated, no `bottom_header` hit rects overlap, and `middle_area.height >= 3` holds across all sizes

#### Scenario: Auto-revealing read-only Title Ref on Themes for title-affecting scopes
- **WHEN** the user opens `Themes`, selects a preset with a paired window title under `Lines + Title` or `Full` scope, and later switches scope to `Lines Only` or switches tabs away from `Themes`
- **THEN** `4 Live Preview` auto-reveals the dimmed read-only `Ref Title` row with a tight-capped `● Title Ref (auto)` indicator during staging and automatically collapses it back to the user's manual Reference toggle state upon changing scope or leaving `Themes`

### Requirement: Kind-filtered Themes browser with 5-dot swatches, live Theme BG toggle, and Welcome starter color picker
The `Themes` tab SHALL render tight-capped active kind filter pills (`All`, `Layout`, `Color`, `Compound`), tight-capped active apply scope pills (`Both`, `Status Line`, `Window Title`), right-capped contrast-lifted selected preset rows with inline 5-dot swatches, and a live `Theme BG` toggle, while `Welcome` renders tight-capped `Starter Preset` and `Starter Color` selector pills with nested `cap_bg` blending inside selected rows.

#### Scenario: Filtering by kind, inspecting 5-dot swatches, toggling Theme BG, and composing Welcome starters
- **WHEN** the user cycles `Themes` kind filters via `f`/`F` or clicks filter pills, toggles `Theme BG` via `b` or click, highlights a `Color` or `Compound` preset, and chooses both a starter Layout and a starter Color in `Welcome` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** active Themes kind tabs, active scope pills, and Welcome starter selector pills render tight `U+E0B6`/`U+E0B4` caps (blending `cap_bg` with `Color::DarkGray` on selected Welcome rows), selected Themes rows apply `lift_selected_row_contrast` and terminate with `U+E0B4` at `width - 1`, inline 5-dot swatches render palette colors, `b` toggles `config.globals.use_theme_bg` live with undo support, and all hit rects match rendered bounds
