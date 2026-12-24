# Spec Delta

## ADDED Requirements

### Requirement: Global cap and default separator Symbol Picker wiring in Settings
The Settings window SHALL open the shared Option A rounded Symbol Picker modal when activating (`Enter`, `Space`, or click) `Default Separator`, global `Start Cap`, or global `End Cap`, while preserving `h`/`l`/`Left`/`Right` preset stepping on `Default Separator` and `Backspace`/`Delete` clearing back to `None`.

#### Scenario: Editing global default separator, start cap, and end cap via Symbol Picker
- **WHEN** a user opens Settings (`,`) and activates `Default Separator`, `Start Cap`, or `End Cap`
- **THEN** the Option A rounded Symbol Picker opens on the `Caps` tab, stages live preview updates in `[4] Live Preview` without mutating `config`, commits accepted edits as a single undoable `HistoryStack` mutation, and clears back to `None` via `Backspace`/`Delete` or `( None )`

### Requirement: Global cap color rows and center_mode stepper in Settings
The Settings window SHALL expose global `Start Cap Color` and `End Cap Color` compact swatch rows opening the shared Visual Color Picker with `( × )` clear parity, and SHALL expose a global `Center Mode` (`Off | Literal | Mirror`) stepper row cycling `config.globals.center_mode` via `h`/`l`, `Left`/`Right`, `+`/`-`, `Enter`/`Space`, or click.

#### Scenario: Configuring global cap colors and Center Mode with undo and live preview
- **WHEN** a user opens Settings (`,`), selects `Start Cap Color` or `End Cap Color` to pick or clear a color, and steps `Center Mode` across `Off`, `Literal`, and `Mirror`
- **THEN** live previews update immediately (including staged picker previews), accepted edits commit as undoable mutations on `HistoryStack`, and `( × )` clears cap colors back to `None` (auto pill-blend / Inherit)

### Requirement: Settings Option A styling, hit-rect alignment, and Nerd Font Off parity
All new Settings cap, cap-color, and `Center Mode` rows SHALL use split-edge form alignment (dimmed `·` leaders when unselected, flush-right controls), right-capped `DarkGray` selected bars with `lift_selected_row_contrast`, zero square-bracket chrome, aligned mouse hit rects, and zero BMP PUA (`U+E000..=U+F8FF`) codepoints when Nerd Font is Off across `160x45`..`40x12`.

#### Scenario: Verifying Settings new rows across responsive viewports and Nerd Font modes
- **WHEN** the Settings modal renders at `(160, 45)`, `(120, 35)`, `(80, 24)`, `(60, 20)`, `(40, 16)`, and `(40, 12)` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** scrolling keeps all rows reachable with exact row and `( × )` clear hit rects, zero square-bracket chrome renders, and `NerdFontMode::Off` emits zero `U+E000..=U+F8FF` codepoints
