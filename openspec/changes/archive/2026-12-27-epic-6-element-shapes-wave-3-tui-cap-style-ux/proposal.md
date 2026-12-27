# Proposal

## Why

Configuring capped elements in the workbench TUI currently takes 5+ separate edits across Settings (`Start Cap`, `End Cap`, `Default Separator`, `Padding Left`, `Padding Right`) and individual widget `bg` rows in Property Inspector, with no single place to pick a cap pair, single-symbol ribbon/parallelogram, chained Powerline mode, or `Capsule Fill` behavior while previewing the live result. Wave 3 brings the Wave 1–2 shape engine and recipe catalog into the Option A rounded workbench TUI (`tui-rounded-design-system`) with live staged preview, single undoable commits, and full responsive and Nerd Font On/Off parity.

## What Changes

- **Unified Option A Rounded Cap Style & Capsule Fill Controls in Settings**:
  - Add an **Element Shape / Cap Style** selector (powered by Wave 2's curated Cap Pair, Single-Symbol, Cutout, and Chained Powerline catalog plus custom pair/single-symbol picking) and a **`Capsule Fill`** (`Auto | On | Off`) selector inside the Option A rounded (`BorderType::Rounded`, zero square-bracket chrome) Settings window.
  - Keep fine-grained `Start Cap`, `End Cap`, `Center Mode`, `Default Separator`, `Padding`, and per-widget Inspector overrides accessible underneath, and harmonize or replace the read-only `Powerline (E8)` placeholder slot cleanly.
  - Stage previews non-destructively via `WorkbenchApp::effective_preview_config()` and commit accepted edits as a single undoable mutation on `HistoryStack`.
- **Themes, Inspector, & Live Preview Polish**:
  - Ensure `[4] Live Preview`, Property Inspector widget preview, and `Themes` tab previews accurately reflect `palette.surface`, `capsule_fill`, inward cutouts, and chained Powerline transitions across Nerd Font On and Off.
- **Option A Chrome, Hit-Rect, & Responsive Verification**:
  - Enforce `tui-rounded-design-system` primitives (`rounded_block`, `soft_pill_spans_on_bg` with `cap_bg`, `action_button_slot_spans`, `selected_row_line` with `lift_selected_row_contrast`, `split_form_row_line` with dimmed `·` leaders, `TuiIcons`), zero square-bracket chrome, aligned mouse hit rects, and headless `TestBackend` assertions across `(160, 45)`..`(40, 12)` with zero BMP PUA (`U+E000..=U+F8FF`) codepoints when Nerd Font is Off.
- **Handoff Output**: Tier 2 investigation will produce `specs/`, `design.md`, `tasks.md`, and proposal-only Tier 3 phase handoffs named `epic-6-element-shapes-wave-3-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `tui-cap-style-selector`: Option A rounded Element Shape / Cap Style selector, `Capsule Fill` (`Auto | On | Off`) control, live staged preview, single undoable commit, and responsive `TestBackend` / Nerd Font Off parity contract.

### Modified Capabilities
- `tui-settings-window`: Add Element Shape / Cap Style and `Capsule Fill` rows (and update `Powerline (E8)` slot status) while preserving split-edge alignment and hit rects.
- `tui-symbol-picker-and-preview-modes`: Integrate or pair Symbol Picker with pair/single-symbol shape selection if applicable while preserving Option A modal chrome and Nerd Font Off parity.
- `tui-decluttered-chrome-and-theme-browser`: Ensure `Themes` tab previews and swatches reflect `palette.surface` and orthogonal pilled/capped layout composition cleanly.

## Impact

- **Parent Epic**: `openspec/changes/epic-6-element-shapes/`
- **Depends on**: `epic-6-element-shapes-wave-1-surface-and-shape-engine`, `epic-6-element-shapes-wave-2-cap-presets-and-cli`
- **Consumed by**: Final epic verification and archive
- **Primary modules**: `src/tui/settings.rs`, `src/tui/symbol_picker.rs`, `src/tui/themes.rs`, `src/tui/inspector.rs`, `src/tui/app.rs`, `src/tui/events.rs`, `tests/tui_*.rs`
- **TUI Parity Impact**: Directly affects TUI Settings (and optionally Symbol Picker / Themes), requiring full Nerd Font ON/OFF PUA-free parity (zero `U+E000..=U+F8FF` when Off), exact mouse hit-rect alignment, and responsive layout verification across `(160, 45)`..`(40, 12)` with zero square-bracket chrome.
- **Open Questions to Investigate**:
  1. Should the Element Shape / Cap Style control in Settings open a compact Option A rounded modal/preset picker, cycle inline with a trigger into a `Shapes` tab in `SymbolPicker`, or offer both inline stepping and modal preview?
  2. How should selecting a custom single symbol work in the TUI (e.g., choosing between Mirror Pair, Cutout Ribbon, Same Both Ends, or Start/End Only in one step without modal nesting)?
  3. Should the existing read-only `Powerline (E8)` row in `settings.rs` and `inspector.rs` be replaced by the active Chained Powerline / Element Shape controls, or kept as a separate note?
  4. Should `Themes` tab 5-dot color swatches surface `palette.surface` or stay on existing 5-dot semantic accents while showing surface fill directly in `[4] Live Preview`?
