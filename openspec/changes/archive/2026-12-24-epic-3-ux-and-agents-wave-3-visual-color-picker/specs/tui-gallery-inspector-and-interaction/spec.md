# Spec Delta

## ADDED Requirements

### Requirement: Single-row compact color swatch controls in Property Inspector
The Property Inspector SHALL replace the 3-row linear color stepper controls (`ColorMode`, `ColorValue`, `ColorClear`) for widget `fg`, `bg`, and `OptionKind::Color` slots with a single compact rounded swatch row (`<Label>   ● <value>   ( Pick )   ( × )`) that opens the shared Visual Color Picker modal on `Enter`/`Space`/click and clears directly to `Inherit` (`None`) via `Backspace`/`Delete` or clicking `( × )` as an undoable edit.

#### Scenario: Opening the Visual Color Picker or clearing a color directly from an Inspector swatch row
- **WHEN** the user inspects a widget with `fg`, `bg`, or `OptionKind::Color` in the Property Inspector, activates the single color row to pick `#89b4fa` in the modal, and later presses `Backspace` or clicks `( × )` on the row
- **THEN** each color slot occupies exactly one Inspector row displaying its live colored swatch dot and value, confirming in the modal applies `#89b4fa` with undo support, and pressing `Backspace` or clicking `( × )` clears the slot back to `Inherit` (`None`) via an undoable edit
