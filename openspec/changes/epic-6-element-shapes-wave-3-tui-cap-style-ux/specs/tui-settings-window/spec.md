## MODIFIED Requirements

### Requirement: Read-only v2 global extension slots
The Settings window SHALL display a clean, read-only placeholder row for future v2 global Gradient (`E4`) defaults without mutating `config.globals` or `config.extra`, removing the superseded `Powerline (E8)` placeholder now that Chained Powerline is live via `Element Shape` and `Cap Join`.

#### Scenario: Viewing v2 global placeholders in Settings
- **WHEN** the user scrolls through the Settings window
- **THEN** the read-only placeholder for v2 Gradient (`E4`) is visible without mutating config when activated, and the superseded `Powerline (E8)` placeholder row is no longer shown

## ADDED Requirements

### Requirement: Element Shape, Capsule Fill, and Cap Join controls in Settings
The Settings window SHALL expose split-edge `Element Shape` (inline `←`/`→` stepper across `builtin_cap_shapes()` plus `Enter`/click opening the Option A Element Shape Picker modal), `Capsule Fill` (`Auto | On | Off`), and `Cap Join` (`Standalone | Chained`) controls above `Start Cap` / `End Cap`, updating `[4] Live Preview` immediately with single-step `HistoryStack` undo/redo while preserving fine-grained cap and `Center Mode` rows underneath.

#### Scenario: Stepping Element Shape, Capsule Fill, and Cap Join inline and opening Shape Picker
- **WHEN** the user opens Settings (`,`), steps `Element Shape`, `Capsule Fill`, and `Cap Join` via keyboard or click, presses `Enter` on `Element Shape`, and runs `Ctrl+Z`
- **THEN** inline stepping mutates `config.globals` as undoable edits updating `[4] Live Preview` immediately, `Enter` opens the Option A rounded Element Shape Picker modal, and all row and stepper hit rects stay aligned across `160x45`..`40x12`
