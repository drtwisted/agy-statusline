# Spec Delta

## ADDED Requirements

### Requirement: Option A rounded gallery cards and color-coded semantic Inspector controls
The Widget Gallery, Property Inspector, and surrounding workbench chrome SHALL render every pane, gallery tile, and Window Title Strip with `BorderType::Rounded`, replace square-bracket chrome with soft pills (with Nerd Font rounded caps on active tabs when enabled), and render Inspector boolean options (`OptionBool`) as color-coded switches, multi-select lists (`OptionMultiSelectItem`, `HideConditionRow`) as color-coded check-circles, and tri-state overrides (`CommonTriBool`) with `◐ Inherit`.

#### Scenario: Rendering Option A rounded gallery cards and semantic Inspector controls
- **WHEN** the workbench renders the `Status Line` and `Window Title` tabs with an inspected widget exposing `OptionBool`, `OptionMultiSelectItem`, `CommonTriBool`, and `HideConditionRow` rows
- **THEN** every pane, gallery tile, and Window Title Strip frame uses rounded borders (`╭─╮╰─╯`), search uses `⌕`, category chips and Inspector action buttons render as soft pills, section headers use `── Title ──`, steppers use `‹ ›`, binary options render as color-coded switches, multi-select and hide-when items render as color-coded check-circles, and tri-state `Inherit` displays `◐`

#### Scenario: Top navigation strip soft pills and hit-target parity across Nerd Font modes
- **WHEN** the workbench renders the `1` top navigation strip, `4` bottom dock line actions, and `·`-delimited footer under `NerdFontMode::Off` versus `NerdFontMode::On` across `40x12`, `60x20`, `80x24`, `120x35`, and `160x45`
- **THEN** top navigation tabs, dirty indicator `•`, `Settings`, and line actions render as soft pills without square brackets (adding 1-cell Nerd Font rounded caps on active tabs when Nerd Font is enabled), all mouse hit rectangles match rendered pill bounds without overlap, and `middle_area.height >= 3` holds across all viewports
