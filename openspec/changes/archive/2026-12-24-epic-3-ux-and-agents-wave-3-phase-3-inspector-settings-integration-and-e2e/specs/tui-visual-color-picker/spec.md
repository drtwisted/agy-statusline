# Spec Delta

## ADDED Requirements

### Requirement: End-to-end Inspector and Settings Visual Color Picker integration across viewports
The workbench SHALL integrate the Visual Color Picker modal seamlessly from both Property Inspector and Settings swatch rows across `160x45`, `120x35`, `80x24`, `60x20`, and `40x12` viewports and all `ColorLevel` settings (`Truecolor`, `Ansi256`, `Basic16`, `None`), returning focus cleanly to the originating pane or Settings overlay on apply or cancel.

#### Scenario: Completing full end-to-end color picking flows from Inspector and Settings across viewports
- **WHEN** automated headless `TestBackend` workflows open the Visual Color Picker from Property Inspector (`fg`, `bg`, `OptionKind::Color`) and Settings (`globals.fg`, `globals.bg`), browse `Swatches`, `256 Grid`, and `Truecolor` + `#` quick-hex, test invalid hex handling, cancel with `Esc`, apply with `Enter`, undo/redo with `Ctrl+Z`/`Ctrl+Y`, and clear via `Backspace`/click `( × )` across `160x45` down to `40x12`
- **THEN** every flow preserves live preview fidelity, single-undo integrity, accurate WCAG/downsampling footer readouts, clean return to Settings when opened from Settings, and zero layout overlap or panic
