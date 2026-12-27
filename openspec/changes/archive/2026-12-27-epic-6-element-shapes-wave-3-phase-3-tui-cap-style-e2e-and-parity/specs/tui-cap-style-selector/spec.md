## ADDED Requirements

### Requirement: Responsive TestBackend and Nerd Font Off PUA-free parity for cap style UX
All Wave 3 cap-style TUI additions (Settings rows, Element Shape Picker modal, `SymbolPicker` `GlobalCap` Apply Mode bar, and `Themes` detail surface swatches) SHALL render cleanly with zero square-bracket chrome, exact non-overlapping mouse hit rects, and zero BMP PUA (`U+E000..=U+F8FF`) codepoints under `NerdFontMode::Off` across all nine canonical `TestBackend` sizes (`160x45`, `120x35`, `96x24`, `80x24`, `76x24`, `75x24`, `60x20`, `40x16`, `40x12`).

#### Scenario: Verifying Wave 3 TUI screens across all canonical sizes under Nerd Font On and Off
- **WHEN** headless `TestBackend` renders Settings, Element Shape Picker, `SymbolPicker` (`GlobalCap`), and `Themes` at `(160, 45)`, `(120, 35)`, `(96, 24)`, `(80, 24)`, `(76, 24)`, `(75, 24)`, `(60, 20)`, `(40, 16)`, and `(40, 12)` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** zero panics or overlapping hit rects occur, zero square-bracket chrome renders, and `NerdFontMode::Off` emits zero `U+E000..=U+F8FF` codepoints
