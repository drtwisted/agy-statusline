# Proposal

## Why

Wave 3's Settings controls, Element Shape Picker modal, `SymbolPicker` `GlobalCap` `Apply Mode`, and `Themes` detail surface swatches must be locked down end-to-end with headless Ratatui `TestBackend` assertions across every canonical viewport size (`160x45`..`40x12`), both `NerdFontMode::On` and `NerdFontMode::Off`, mouse hit-rect alignment, single-undo `HistoryStack` behavior, and Option A rounded zero-bracket compliance.

## What Changes

- **`tests/tui_cap_style.rs` (and any existing `tests/tui_*.rs` referencing removed `Powerline (E8)`)**:
  - Add headless `TestBackend` E2E tests verifying:
    - Settings `Element Shape`, `Capsule Fill`, and `Cap Join` inline stepping, click hit rects, and `Ctrl+Z` / `Ctrl+Y` undo/redo.
    - Element Shape Picker modal open, keyboard/mouse selection across all 5 groups, `Keep Spacing` switch, live staged preview in `[4] Live Preview` without mutating `config`, `Esc` cancel zero-mutation, and `Enter` / `( Apply )` single-undo commit.
    - `SymbolPicker` `GlobalCap` `Apply Mode` (`This Edge` | `Mirror Pair` | `Cutout Both` | `Chained`) keyboard `m` and mouse click cycling, live staged preview, single-undo commit, and cancel isolation.
    - `Themes` detail pane `Surface` / `Surface Alt` swatches + orthogonal `pilled`/`powerline` × `Color` live preview.
    - Full 9-size responsive matrix `(160, 45)`, `(120, 35)`, `(96, 24)`, `(80, 24)`, `(76, 24)`, `(75, 24)`, `(60, 20)`, `(40, 16)`, `(40, 12)` under `NerdFontMode::On` and `NerdFontMode::Off` asserting zero panics, zero overlapping hit rects, zero square-bracket chrome, and zero BMP PUA (`U+E000..=U+F8FF`) codepoints when Off.
    - `docs_stay_synced_with_public_tui_design_system_helpers` and full workspace `cargo test` + `cargo clippy --all-targets -- -D warnings`.

## Capabilities

### New Capabilities
- `tui-cap-style-selector`: Complete Option A TUI Cap Style selector, modal, and responsive `TestBackend` parity verification.

### Modified Capabilities
- None.

## Impact

- **Parent Wave**: `openspec/changes/epic-6-element-shapes-wave-3-tui-cap-style-ux/`
- **Depends on**: `epic-6-element-shapes-wave-3-phase-1-settings-shape-controls-and-picker-modal`, `epic-6-element-shapes-wave-3-phase-2-symbol-picker-apply-mode-and-themes-surface`
- **Downstream consumers**: Final Wave 3 archive and completion of `epic-6-element-shapes`
- **Verification**: `cargo test --test tui_cap_style`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, `openspec validate --specs --strict --report findings`
