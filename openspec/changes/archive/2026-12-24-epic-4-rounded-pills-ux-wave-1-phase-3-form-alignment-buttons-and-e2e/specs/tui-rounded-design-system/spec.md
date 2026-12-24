# Spec Delta

## ADDED Requirements

### Requirement: Selected action buttons as tight rounded-capped pills
When an action button is selected in a modal dialog button row or a list-view action row, the TUI SHALL drop surrounding parentheses and render a tight rounded-capped solid accent pill (`<U+E0B6><label><U+E0B4>` under Nerd Font ON, `" <label> "` solid pill under OFF, with `cap_bg` blended inside selected rows), keeping a fixed `display_width(label) + 4` slot in horizontal modal button rows while unselected buttons remain `( <label> )`.

#### Scenario: Focusing modal dialog buttons and list action rows without horizontal jitter
- **WHEN** focus moves across action buttons in Quit Guard, Import/Export, Corrupt Overwrite, Host Conflict, Help, Inspector, Settings, Host, or Welcome under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** the focused button renders as a tight rounded-capped solid accent pill without parentheses, sibling buttons in horizontal rows remain at identical x-coordinates, unselected buttons stay `( label )`, and mouse click hit rects align with rendered buttons

### Requirement: Full-width right-capped selected item highlights
Selected list rows across Inspector, Settings, Themes, Host, Welcome, and Import/Export SHALL render via `selected_row_line` filling columns `0..(width - 1)` with `Color::DarkGray`, applying `lift_selected_row_contrast`, and placing `U+E0B4` (`fg = Color::DarkGray, bg = Reset`) in column `width - 1` when Nerd Font is enabled, falling back to full-width rectangular highlight with zero BMP PUA glyphs when OFF.

#### Scenario: Rendering right-capped selected rows with contrast lifting under Nerd Font On versus Off
- **WHEN** a list row is highlighted across Inspector, Settings, Themes, Host, Welcome, or Import/Export at `160x45` down to `40x12`
- **THEN** `NerdFontMode::On` fills `0..(width - 1)` with `Color::DarkGray` and places `U+E0B4` at column `width - 1` without clipping or leaking `Color::DarkGray` fg / `Modifier::DIM` text, and `NerdFontMode::Off` fills `0..width` with `Color::DarkGray` and zero BMP PUA glyphs

### Requirement: Split-edge form rows with dimmed dot leaders and flush-right checklists
Form rows across Inspector, Settings, Welcome, Host, and Dialogs SHALL use `split_form_row_line` aligning labels flush-left (without trailing `:`) and interactive controls or checklist check-circles flush-right against a consistent right edge (`width - 1` when Nerd Font is ON, `width` when OFF), drawing dimmed `·` leaders on unselected rows and spaces on selected rows while keeping right-aligned hit rects exact.

#### Scenario: Rendering split-edge form rows and checklists across unselected, selected, and narrow widths
- **WHEN** form rows (switches, steppers, tri-state indicators, text fields, color swatch rows, and `hide_when`/multi-select checklists) render unselected versus selected at `160x45` through `40x12`
- **THEN** labels align flush-left without trailing `:`, controls and check-circles align flush-right with zero horizontal shift when selection moves, unselected rows fill gaps >= 3 cols with dimmed `·` leaders while selected rows use clean spaces inside the `DarkGray` bar, narrow rows truncate labels cleanly before colliding with controls, and right-aligned `( × )` / stepper hit rects stay exact
