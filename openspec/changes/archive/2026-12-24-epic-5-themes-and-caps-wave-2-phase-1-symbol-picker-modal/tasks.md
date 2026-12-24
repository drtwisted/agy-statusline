# Tasks

## 1. Symbol Picker State Machine & Curated Catalog

- [x] 1.1 Create `src/tui/symbol_picker.rs` with `CapSide`, `SymbolPickerTarget`, `SymbolPickerTab`, `SymbolEntry`, `SymbolPickerInputMode`, `SymbolPickerFooterFocus`, `SymbolPickerLayoutRects`, and `SymbolPickerState`, implementing curated `Caps`, `NerdFont`, `Emoji`, and `Symbols` catalogs with strict BMP PUA (`U+E000..=U+F8FF`) filtering when Nerd Font is Off, smart initial tab selection, `/` live search across visible tabs, `c` custom text input (control-char sanitized), and `( Default )` / `( None )` semantics.

## 2. Option A Rounded Modal Renderer & Uniform Grid Hit Rects

- [x] 2.1 Implement `render_symbol_picker_modal` in `src/tui/symbol_picker.rs` using `rounded_block`, `soft_pill_spans_on_bg` / `soft_pill_width`, `action_button_slot_spans` (`fixed_slot = true` for modal footer buttons), and `action_pill_span` for top-right close, with `display_width_plain`-aware uniform 2D grid cells (supporting 2-cell emojis without border drift), live staged-symbol readout, exact mouse hit rects, zero square-bracket chrome, and zero BMP PUA emission when Nerd Font is Off across `160x45`..`40x12`.

## 3. Workbench App, Chrome, Input & Module Wiring

- [x] 3.1 Wire `symbol_picker: SymbolPickerState` into `src/tui/mod.rs`, `src/tui/app.rs` (`open_symbol_picker`, `refresh_symbol_picker_preview`, `apply_symbol_picker`, `cancel_symbol_picker`, `effective_preview_config` staging, single undoable `HistoryStack` commit for all 5 `SymbolPickerTarget` variants), `src/tui/chrome.rs` (modal z-layer rendering), and `src/tui/input.rs` (keyboard and mouse event handling).

## 4. Unit & Headless `TestBackend` Verification

- [x] 4.1 Add unit tests in `src/tui/symbol_picker.rs` and headless Ratatui `TestBackend` integration tests in `tests/tui_symbol_picker.rs` verifying smart default tabs, Nerd Font On vs Off tab visibility & zero BMP PUA (`U+E000..=U+F8FF`) parity, `/` live search, `c` custom text entry, `( Default )` / `( None )`, `effective_preview_config` live staging + single undoable `HistoryStack` commit + `Esc` cancel revert, uniform 2-cell emoji cell alignment, and mouse hit-rect alignment across all 9 canonical viewports (`160x45`, `120x35`, `96x24`, `80x24`, `76x24`, `75x24`, `60x20`, `40x16`, `40x12`).
- [x] 4.2 Run `cargo test --lib tui::`, `cargo test`, and `cargo clippy --all-targets -- -D warnings` and confirm zero errors or warnings.
