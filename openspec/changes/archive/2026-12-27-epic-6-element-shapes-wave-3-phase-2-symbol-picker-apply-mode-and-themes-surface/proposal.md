# Proposal

## Why

Power users picking arbitrary custom glyphs in `SymbolPicker` for global caps cannot yet turn a single glyph into an auto-mirrored pair, cutout ribbon, or chained Powerline transition in one commit; Property Inspector still displays a stale `Powerline (E8)` placeholder; and the `Themes` detail pane does not yet display `palette.surface` and `palette.surface_alt` swatches alongside `[4] Live Preview`.

## What Changes

- **`src/tui/symbol_picker.rs` & `src/tui/{app,input,interaction}.rs`**:
  - Add `SymbolApplyMode` (`ThisEdge`, `MirrorPair`, `CutoutBoth`, `Chained`) and render a compact Option A pill `Apply:` toggle bar inside `SymbolPicker` when `target` is `SymbolPickerTarget::GlobalCap { .. }` (cycled via `m` outside text input or clicked directly, zero modal nesting).
  - Wire `SymbolApplyMode` into `WorkbenchApp::effective_preview_config()` and `commit_symbol_picker()` for live staged preview and single undoable `HistoryStack` commits with PUA-free Nerd Font Off parity.
- **`src/tui/inspector.rs`**:
  - Remove the superseded `Powerline (E8)` read-only placeholder row (keeping `Gradient (E4)` and `Custom Command (D4)`).
- **`src/tui/themes.rs`**:
  - Keep compact 5-dot semantic accent swatches on preset list rows unchanged, and display labeled `Surface` and `Surface Alt` swatch indicators in the `Themes` detail pane whenever the highlighted preset carries `palette.surface` / `surface_alt`.
- **Tests (`src/tui/symbol_picker.rs`, `src/tui/inspector.rs`, `src/tui/themes.rs`)**:
  - Verify all four `SymbolApplyMode` modes (preview, commit, single undo, cancel, hit rects, NF-off PUA-free), Inspector v2 slot cleanup, and Themes detail `Surface` / `Surface Alt` swatch rendering.

## Capabilities

### New Capabilities
- None.

### Modified Capabilities
- `tui-symbol-picker-and-preview-modes`: Add `SymbolApplyMode` pill toggle on `GlobalCap` targets.
- `tui-decluttered-chrome-and-theme-browser`: Display `Surface` and `Surface Alt` swatch indicators in `Themes` detail pane while preserving compact 5-dot list row swatches.

## Impact

- **Parent Wave**: `openspec/changes/epic-6-element-shapes-wave-3-tui-cap-style-ux/`
- **Depends on**: `epic-6-element-shapes-wave-3-phase-1-settings-shape-controls-and-picker-modal`
- **Downstream consumers**: `epic-6-element-shapes-wave-3-phase-3-tui-cap-style-e2e-and-parity`
- **Verification**: `cargo test --lib tui::symbol_picker`, `cargo test --lib tui::inspector`, `cargo test --lib tui::themes`, `cargo clippy --all-targets -- -D warnings`
