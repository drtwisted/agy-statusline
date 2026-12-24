# Spec Delta

## ADDED Requirements

### Requirement: Option A rounded gallery cards and color-coded semantic Inspector controls
The Widget Gallery and Property Inspector SHALL render every gallery tile and Window Title Strip container with `BorderType::Rounded`, replace square bracket category/action badges with soft pills, and render Inspector boolean options (`OptionBool`) as color-coded switches, multi-select items (`OptionMultiSelectItem`, `HideConditionRow`) as color-coded rounded check-circles, and tri-state fields (`CommonTriBool`) with the `◐` `Inherit` indicator.

#### Scenario: Rendering Option A rounded gallery cards and semantic Inspector controls
- **WHEN** the workbench renders the `Status Line` and `Window Title` tabs with an inspected widget exposing `OptionBool`, `OptionMultiSelectItem`, `CommonTriBool`, and `HideConditionRow` rows
- **THEN** every gallery tile and Title Strip frame uses rounded borders (`╭─╮╰─╯`), Inspector action buttons render as soft pills, binary options render as color-coded switches, multi-select and hide-when lists render as color-coded check-circles, and tri-state `Inherit` displays `◐`
