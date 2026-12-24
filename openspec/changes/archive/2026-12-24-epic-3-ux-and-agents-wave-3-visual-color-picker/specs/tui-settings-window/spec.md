# Spec Delta

## ADDED Requirements

### Requirement: Single-row compact global color swatch controls in Settings
The Settings window SHALL replace the 3-row linear global color stepper controls (`GlobalColorMode`, `GlobalColorValue`, `GlobalColorClear`) for `config.globals.fg` and `config.globals.bg` with single compact rounded swatch rows (`Global Foreground` and `Global Background`) displaying the live swatch dot, active color label, `( Pick )`, and `( × )`, opening the shared Visual Color Picker modal on activation and clearing directly to `Inherit` (`None`) via `Backspace`/`Delete` or clicking `( × )`.

#### Scenario: Picking and clearing global foreground and background colors in Settings
- **WHEN** the user opens Settings, activates the `Global Foreground` or `Global Background` swatch row to choose a color in the Visual Color Picker modal, and later clears it via `Backspace` or clicking `( × )`
- **THEN** the Color Picker opens on top of Settings while keeping `[4] Live Preview` updated live, confirming mutates `config.globals.fg`/`bg` as a single undoable edit, and direct clear resets the global color to `None` with undo/redo support
