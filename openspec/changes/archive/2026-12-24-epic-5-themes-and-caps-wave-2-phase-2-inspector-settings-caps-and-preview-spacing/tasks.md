# Tasks

## 1. Shared Color Slot Extensions & PUA-Safe Symbol Display

- [x] 1.1 Extend `GlobalColorSlot` in `src/tui/app.rs` (`StartCapFg`, `EndCapFg`) and `ColorSlot` in `src/tui/inspector.rs` (`StartCapFg`, `EndCapFg`), updating all exhaustive matches in `src/tui/app.rs` (`apply_color_picker`, `apply_color_picker_target_to_config`, `apply_color_slot_to_widget`), `src/tui/inspector.rs` (`get_color_slot`, `set_color_slot`, `inspector_row_hint`), and `src/tui/settings.rs` (`apply_settings_row`, `render_settings_window`, `format_settings_row`, `get_global_color`, `set_global_color`).
- [x] 1.2 Add a shared `pub(crate) fn format_symbol_display(value: &str, nerd_font: bool) -> String` helper in `src/tui/inspector.rs` (reusing `crate::render::resolve_cap_glyph` if public, or mapping known Powerline caps / replacing BMP PUA `U+E000..=U+F8FF` chars safely when `nerd_font == false`) so stored PUA glyphs never leak into Inspector or Settings rows under Nerd Font Off.

## 2. Property Inspector Cap/Separator Wiring & Borderless Preview Margin

- [x] 2.1 Wire `SymbolPickerModal` into `InspectorRow::OptionGlyph` on `delta == 0` (`Enter`, `Space`, click) while keeping `h`/`l`/`Left`/`Right` preset stepping intact for non-empty `presets`, and add `InspectorRow::CommonCap { side, label }` (`Start Cap`, `End Cap`), `InspectorRow::CommonSeparator` (`Separator`), and `InspectorRow::ColorRow` for `StartCapFg` / `EndCapFg` under `"Common Styling"` in `src/tui/inspector.rs` using `split_form_row_line`, dimmed `·` leaders, `selected_row_line` with `lift_selected_row_contrast`, and `format_compact_color_row` `( × )` clear parity.
- [x] 2.2 Add `Backspace`/`Delete` clearing for `InspectorRow::CommonCap` and `InspectorRow::CommonSeparator` (reverting to `None` / inherit global) in `src/tui/input.rs`, and clear hints in `inspector_row_hint`.
- [x] 2.3 Update `render_inspector` and `render_inspector_preview` in `src/tui/inspector.rs` to reserve a borderless clean margin (`preview_h = 4` when `height >= 10`: header, blank row, 2-col inset preview, blank row; `preview_h = 3` for `6..=9`; `preview_h = 2` for `4..=5`; `1` otherwise), reading `app.effective_preview_config()` for both `globals` and inspected instance so live staged Symbol Picker and Color Picker edits preview immediately while keeping all `row_rects` and `color_clear_rects` aligned.

## 3. Settings Cap/Separator, Cap Colors & Center Mode Wiring

- [x] 3.1 Wire `SymbolPickerModal` into `SettingsRow::GlobalDefaultSeparator` on `delta == 0` (preserving `h`/`l`/`Left`/`Right` preset stepping and `Backspace`/`Delete` clear), and add `SettingsRow::GlobalCap { side, label }` (`Start Cap`, `End Cap`), `SettingsRow::GlobalColorRow` (`StartCapFg`, `EndCapFg`), and `SettingsRow::GlobalCenterMode` (`Off | Literal | Mirror` stepper) in `src/tui/settings.rs`.
- [x] 3.2 Update `handle_settings_key` and `settings_row_supports_stepper` in `src/tui/input.rs` to include `SettingsRow::GlobalCenterMode` stepping (`h`/`l`/`Left`/`Right`/`+`/`-`) and `Backspace`/`Delete` clearing for `SettingsRow::GlobalCap`.

## 4. Tests & Verification

- [x] 4.1 Update existing unit/integration tests affected by `SettingsRow::GlobalDefaultSeparator` opening `SymbolPickerModal` on `Enter`, and add headless `TestBackend` tests across `160x45`, `120x35`, `80x24`, `60x20`, `40x16`, and `40x12` verifying: (a) Inspector preview borderless margins and compaction, (b) live staged Symbol Picker & Color Picker previews in both Inspector and `[4]`, (c) undo/redo on cap/separator/cap-color/`center_mode` edits, (d) row & `( × )` clear hit-rect alignment, and (e) zero square-bracket chrome and zero BMP PUA (`U+E000..=U+F8FF`) codepoints under `NerdFontMode::Off`.
- [x] 4.2 Run `cargo test --lib tui::`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate epic-5-themes-and-caps-wave-2-phase-2-inspector-settings-caps-and-preview-spacing --strict` and confirm all pass with zero warnings.
