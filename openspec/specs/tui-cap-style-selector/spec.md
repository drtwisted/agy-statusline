# tui-cap-style-selector Specification

## Purpose

Defines the Option A rounded Element Shape Picker modal, live staged preview, single-undo commit semantics, and Nerd Font Off PUA-free parity in the interactive workbench TUI.

## Requirements

### Requirement: Option A rounded Element Shape Picker modal with live staged preview and single undo
The workbench TUI SHALL provide an Option A rounded Element Shape Picker modal (`BorderType::Rounded`, zero square-bracket chrome, `selected_row_line`, `cap_bg` pills, `Keep Spacing` switch, fixed-slot buttons) listing all 17 curated recipes grouped by category, staging previews via `effective_preview_config()` without mutating `config`, committing one undoable `HistoryStack` edit on `( Apply )`/`Enter`, and discarding on `( Cancel )`/`Esc`.

#### Scenario: Browsing, previewing, applying, undoing, and cancelling in the Element Shape Picker modal
- **WHEN** the user opens the Element Shape Picker modal from Settings `Element Shape`, navigates across Standalone Solid, Single Cutout, Chained Powerline, Outline, and None recipes, toggles `Keep Spacing`, confirms `( Apply )`, runs `Ctrl+Z`, and separately opens and cancels with `Esc`
- **THEN** `[4] Live Preview` updates live during navigation without mutating `config` or undo history, `( Apply )` commits exactly one undoable edit reverted completely by `Ctrl+Z`, and `Esc` restores the original preview with zero history entries
