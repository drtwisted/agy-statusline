# Proposal

## Why

Symbol selection across widget icons, `custom_symbol`, `separator`, and the new global/per-widget caps and separators needs a single reusable, visual Option A rounded Symbol Picker modal—mirroring `src/tui/color_picker.rs`—with emojis, Nerd Font symbols when available, caps, and ASCII/Unicode symbols instead of linear preset cycling.

## What Changes

- Create `src/tui/symbol_picker.rs` and wire it through `src/tui/mod.rs`, `src/tui/app.rs`, `src/tui/chrome.rs`, and `src/tui/input.rs`, following Option A (`tui-rounded-design-system`) with `BorderType::Rounded`, tight `label + 2` pill tabs (`cap_bg`-blended), fixed-slot `( Apply )` / `( Cancel )` buttons, and zero square-bracket chrome.
- Support categorized tabs (`Caps`, `Nerd Font` [hidden when Nerd Font is unavailable/Off], `Emoji`, and `Symbols`), excluding BMP PUA (`U+E000..=U+F8FF`) glyphs from `Caps` and modal chrome when Nerd Font is Off, with uniform `display_width_plain`-aware grid cells so 2-cell emojis never misalign borders.
- Support `/` live keyword filtering, direct custom symbol entry, `( Default )` / `( None )` quick actions, live preview staging via `effective_preview_config` without mutating `config`, and single undoable `HistoryStack` commit on apply.
- Add unit and headless Ratatui `TestBackend` tests covering `160x45`..`40x12`, mouse hit-rect alignment, and Nerd Font On vs Off PUA-free parity.

## Capabilities

### New Capabilities
- `tui-symbol-picker-and-preview-modes`: Reusable Option A rounded Symbol Picker modal with availability-aware Nerd Font tab, PUA filtering, search/custom entry, and live staged preview.

### Modified Capabilities

## Impact

- Parent wave: `openspec/changes/epic-5-themes-and-caps-wave-2-pickers-and-preview-ux/`
- Depends on: Wave 1 (`epic-5-themes-and-caps-wave-1-caps-and-center-mode`), Wave 2 D-001
- Consumed by: `epic-5-themes-and-caps-wave-2-phase-2-inspector-settings-caps-and-preview-spacing`
- **TUI Parity Impact:** Affects Nerd Font ON/OFF parity (zero `U+E000..=U+F8FF` when Off, hidden `Nerd Font` tab), new modal mouse hit rects (tabs, 2D cells, search/custom, Default/None/Apply/Cancel), and narrow widths (`160x45`..`40x12`).
- Target files: `src/tui/symbol_picker.rs` (new), `src/tui/mod.rs`, `src/tui/app.rs`, `src/tui/chrome.rs`, `src/tui/input.rs`, `tests/tui_*.rs`.
- Verification: `cargo test --lib tui::`, `cargo test`, `cargo clippy --all-targets -- -D warnings`.
