# tui-cap-style-selector Specification

## Purpose

Defines the Option A rounded Element Shape / Cap Style selector, Element Shape Picker modal, `Capsule Fill` and `Cap Join` Settings controls, `SymbolPicker` custom single-symbol `Apply Mode` toggle, `Themes` detail surface swatches, and responsive `TestBackend` / Nerd Font Off parity across `160x45`..`40x12`.

## Requirements

### Requirement: Option A rounded Element Shape Picker modal with live staged preview and single undo
The workbench TUI SHALL provide an Option A rounded Element Shape Picker modal (`BorderType::Rounded`, zero square-bracket chrome, `selected_row_line`, `cap_bg` pills, `Keep Spacing` switch, fixed-slot buttons) listing all 17 curated recipes grouped by category, staging previews via `effective_preview_config()` without mutating `config`, committing one undoable `HistoryStack` edit on `( Apply )`/`Enter`, and discarding on `( Cancel )`/`Esc`.

#### Scenario: Browsing, previewing, applying, undoing, and cancelling in the Element Shape Picker modal
- **WHEN** the user opens the Element Shape Picker modal from Settings `Element Shape`, navigates across Standalone Solid, Single Cutout, Chained Powerline, Outline, and None recipes, toggles `Keep Spacing`, confirms `( Apply )`, runs `Ctrl+Z`, and separately opens and cancels with `Esc`
- **THEN** `[4] Live Preview` updates live during navigation without mutating `config` or undo history, `( Apply )` commits exactly one undoable edit reverted completely by `Ctrl+Z`, and `Esc` restores the original preview with zero history entries

### Requirement: Responsive TestBackend and Nerd Font Off PUA-free parity for cap style UX
All Wave 3 cap-style TUI additions (Settings rows, Element Shape Picker modal, `SymbolPicker` `GlobalCap` Apply Mode bar, and `Themes` detail surface swatches) SHALL render cleanly with zero square-bracket chrome, exact non-overlapping mouse hit rects, and zero BMP PUA (`U+E000..=U+F8FF`) codepoints under `NerdFontMode::Off` across all nine canonical `TestBackend` sizes (`160x45`, `120x35`, `96x24`, `80x24`, `76x24`, `75x24`, `60x20`, `40x16`, `40x12`).

#### Scenario: Verifying Wave 3 TUI screens across all canonical sizes under Nerd Font On and Off
- **WHEN** headless `TestBackend` renders Settings, Element Shape Picker, `SymbolPicker` (`GlobalCap`), and `Themes` at `(160, 45)`, `(120, 35)`, `(96, 24)`, `(80, 24)`, `(76, 24)`, `(75, 24)`, `(60, 20)`, `(40, 16)`, and `(40, 12)` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** zero panics or overlapping hit rects occur, zero square-bracket chrome renders, and `NerdFontMode::Off` emits zero `U+E000..=U+F8FF` codepoints

### Requirement: Wave 3 three-phase atomic decomposition
Wave 3 (`epic-6-element-shapes-wave-3-tui-cap-style-ux`) SHALL decompose into three sequential, independently verifiable Tier 3 phase handoffs preserving the full wave prefix: `epic-6-element-shapes-wave-3-phase-1-settings-shape-controls-and-picker-modal`, `epic-6-element-shapes-wave-3-phase-2-symbol-picker-apply-mode-and-themes-surface`, and `epic-6-element-shapes-wave-3-phase-3-tui-cap-style-e2e-and-parity`.

#### Scenario: Verifying Wave 3 phase handoff scaffolding
- **WHEN** Wave 3 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase handoffs exist under `openspec/changes/` and appear in `openspec list` with concrete file and test scopes tied back to Wave 3
