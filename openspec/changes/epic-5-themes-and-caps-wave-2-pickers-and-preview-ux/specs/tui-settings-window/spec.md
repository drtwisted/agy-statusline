## ADDED Requirements

### Requirement: Global cap, separator Symbol Picker, cap color, and center_mode controls in Settings
The Settings window SHALL wire `default_separator`, global `start_cap`, and global `end_cap` to the shared Option A rounded Symbol Picker modal, expose global `start_cap_fg` and `end_cap_fg` compact swatch rows opening the shared Visual Color Picker, and expose a global `center_mode` (`Off | Literal | Mirror`) stepper using split-edge form rows with dimmed `·` leaders, right-capped selected rows with `lift_selected_row_contrast`, and Nerd Font Off PUA-free parity.

#### Scenario: Configuring global caps, cap colors, separator, and center_mode in Settings
- **WHEN** the user opens Settings (`,`), opens the Symbol Picker on `Default Separator`, `Start Cap`, or `End Cap`, picks `Start Cap Color` or `End Cap Color`, or cycles `Center Mode` across `Off`, `Literal`, and `Mirror`
- **THEN** `[4] Live Preview` updates immediately (live-previewed while pickers are open), accepted changes commit as undoable edits on `HistoryStack`, and all Settings controls remain clickable and PUA-free under Nerd Font Off across `160x45`..`40x12`
