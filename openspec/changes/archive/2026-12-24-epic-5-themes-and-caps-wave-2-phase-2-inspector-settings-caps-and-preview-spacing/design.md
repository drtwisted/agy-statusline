# Design

## Context

See `proposal.md` and parent Wave 2 design (`openspec/changes/epic-5-themes-and-caps-wave-2-pickers-and-preview-ux/design.md`, D-001 & D-002). Phase 1 already built `src/tui/symbol_picker.rs` and wired `WorkbenchApp::{open_symbol_picker, refresh_symbol_picker_preview, apply_symbol_picker, cancel_symbol_picker}` and `effective_preview_config()` for all 5 `SymbolPickerTarget` variants (`InspectorOptionGlyph`, `InspectorWidgetCap`, `InspectorWidgetSeparator`, `GlobalCap`, `GlobalDefaultSeparator`). Wave 1 already landed `start_cap`, `end_cap`, `start_cap_fg`, `end_cap_fg`, `separator`, and `CenterMode` on `GlobalConfig` / `WidgetInstance`.

## Goals / Non-Goals

**Goals:**
- Wire the existing `SymbolPickerModal` into every symbol/glyph/cap/separator row in `src/tui/inspector.rs` and `src/tui/settings.rs`.
- Add per-widget `start_cap_fg` / `end_cap_fg` compact Color Picker rows in Inspector and global `start_cap_fg` / `end_cap_fg` compact Color Picker rows + `center_mode` stepper in Settings.
- Implement borderless clean margins around `render_inspector_preview` using `app.effective_preview_config().globals`.
- Preserve Option A rounded styling, `lift_selected_row_contrast`, zero square-bracket chrome, Nerd Font Off PUA-free parity, and exact mouse hit-rect alignment across `160x45`..`40x12`.

**Non-Goals:**
- Changing `src/tui/symbol_picker.rs` internals (already completed in Phase 1).
- Adding `RenderOptions::edit_mode` or `[4] Live Preview` Edit/In-Use header pill (Phase 3).
- Touching `src/render/` or `src/config/`.

## Decisions

### 1. Activation vs. Preset Stepping Parity
- On `InspectorRow::OptionGlyph` and `SettingsRow::GlobalDefaultSeparator`:
  - `delta == 0` (`Enter`, `Space`, click) opens the shared `SymbolPickerModal` (`InspectorOptionGlyph` with `allows_default: true`; `GlobalDefaultSeparator`).
  - `delta != 0` (`h`/`l`/`←`/`→`) preserves quick preset cycling when presets are non-empty so keyboard users retain fast stepping and existing preset-stepping tests remain valid.
  - `Backspace`/`Delete` clears `InspectorRow::CommonCap` / `CommonSeparator` back to `None` (inherit global), `SettingsRow::GlobalCap` back to `None` (unset), and `SettingsRow::GlobalDefaultSeparator` back to `None`.
- Note on `TextCapture::SettingsDefaultSeparator`: `apply_settings_row(..., sep_row, 0)` now opens the Symbol Picker instead of inline `TextCapture::SettingsDefaultSeparator`; existing unit/integration tests that asserted `TextCapture::SettingsDefaultSeparator` on `Enter` will be updated to exercise the Symbol Picker modal cleanly (keeping `commit_settings_text_capture` intact only if needed to avoid unrelated deletions, or updating its call sites minimally).

### 2. New Inspector Rows & `ColorSlot` Variants
- Extend `ColorSlot` in `src/tui/inspector.rs`:
  - `StartCapFg` (`inst.start_cap_fg`)
  - `EndCapFg` (`inst.end_cap_fg`)
  - Update exhaustive matches in `src/tui/inspector.rs` (`get_color_slot`, `set_color_slot`, `inspector_row_hint`) and `src/tui/app.rs` (`apply_color_slot_to_widget`). `ColorPickerTarget::is_bg()` remains `false` for both cap-fg slots.
- Extend `InspectorRow` in `src/tui/inspector.rs` under `"Common Styling"`:
  - `CommonCap { side: CapSide, label: &'static str }` (`Start Cap`, `End Cap`) — `None` displays `"Inherit"`, `Some("")` displays `"None"`, `Some(s)` displays literal `s` (replacing PUA glyphs with `"P"`? No: under Nerd Font Off, display `"(NF)"` or sanitize? Wait: let's display literal string when Nerd Font is On, and if Nerd Font is Off and the string contains any BMP PUA char `U+E000..=U+F8FF`, display the Wave 1 safe fallback / PUA-free label like `"(cap)"` so zero PUA codepoints ever leak into Inspector rows under Nerd Font Off!).
  - `CommonSeparator` (`Separator`) — same `Inherit` / `None` / literal formatting (with PUA-free fallback when Nerd Font is Off).
  - `ColorRow { slot: ColorSlot::StartCapFg, label: "Start Cap Color".to_owned() }`
  - `ColorRow { slot: ColorSlot::EndCapFg, label: "End Cap Color".to_owned() }`
- Keep `inspector_row_hint` concise for each new row, and support `Backspace`/`Delete` clearing in `src/tui/input.rs` (`handle_inspector_key`).

### 3. New Settings Rows & `GlobalColorSlot` Variants
- Extend `GlobalColorSlot` in `src/tui/app.rs`:
  - `StartCapFg` (`cfg.globals.start_cap_fg`)
  - `EndCapFg` (`cfg.globals.end_cap_fg`)
  - Update exhaustive matches in `src/tui/app.rs` (`apply_color_picker`, `apply_color_picker_target_to_config`) and `src/tui/settings.rs` (`apply_settings_row`, `render_settings_window`, `format_settings_row`, `get_global_color`, `set_global_color`).
- Extend `SettingsRow` in `src/tui/settings.rs` under `"Global Status Line Styling (E9)"`:
  - `GlobalCap { side: CapSide, label: &'static str }` (`Start Cap`, `End Cap`) — opens `SymbolPickerTarget::GlobalCap`. Formats `None` as `"None"` and `Some(s)` as literal `s` (PUA-free fallback when Nerd Font is Off!).
  - `GlobalColorRow { slot: GlobalColorSlot::StartCapFg }` (`"Start Cap Color"`)
  - `GlobalColorRow { slot: GlobalColorSlot::EndCapFg }` (`"End Cap Color"`)
  - `GlobalCenterMode` (`"Center Mode"`) — steps `CenterMode::{Off, Literal, Mirror}` via `stepper_text`; supports `h`/`l`/`←`/`→`/`+`/`-`, `Enter`/`Space`, and click (split-left/right? Or cycle forward on click/Enter).
  - Add `GlobalCenterMode` to `settings_row_supports_stepper` in `src/tui/input.rs`, and handle `Backspace`/`Delete` for `GlobalCap` in `handle_settings_key`.

### 4. PUA-Free Display Helper for Stored Cap/Separator/Glyph Values
- A user's config may contain Powerline PUA glyphs (e.g., `"\u{e0b6}"`) while the TUI runs with `NerdFontMode::Off`.
- Add a tiny local helper `format_symbol_display(value: &str, nerd_font: bool) -> String` (shared via `pub(crate)` or inside `inspector.rs` and imported by `settings.rs`) that returns `value` when `nerd_font == true` or when `value` contains no BMP PUA char (`'\u{e000}'..='\u{f8ff}'`), and maps known Powerline caps / falls back to Wave 1's `resolve_cap_glyph(value, false)` or PUA-stripped placeholder (`"‹cap›"` / `"(glyph)"`) when `nerd_font == false` so zero PUA codepoints ever render under Nerd Font Off!
  - Let's reuse `crate::render::resolve_cap_glyph` if it's already `pub`! (Implementer checks `src/render/` exports first.)

### 5. Borderless Clean Margin in `render_inspector_preview` (D-002)
- In `src/tui/inspector.rs`:
  - Preview height calculation in `render_inspector`:
    - `area.height >= 10` -> `preview_h = 4` (Row 0: header, Row 1: blank, Row 2: preview inset `2` cols left/right, Row 3: blank).
    - `area.height >= 6` -> `preview_h = 3` (Row 0: header, Row 1: preview inset `2` cols left/right, Row 2: blank).
    - `area.height >= 4` -> `preview_h = 2` (Row 0: header, Row 1: preview).
    - else -> `preview_h = 1` (Row 0: header).
  - Inside `render_inspector_preview`, read `let preview_cfg = app.effective_preview_config();` and pass `&preview_cfg.globals` to `render_instance_preview_line` (and if `InspectorTarget::StatusLineWidget`/`TitleWidget` is active, resolve the inspected instance from `preview_cfg` so staged per-widget cap/color/glyph changes appear live inside the Inspector preview too!).
  - Horizontal inset: `let inset: u16 = if area.width >= 8 { 2 } else { 0 };` and pass `preview_width = area.width.saturating_sub(inset.saturating_mul(2))`.
  - Use `row_rect` derived from `list_y = area.y.saturating_add(preview_h)`, keeping `app.inspector.row_rects` and `app.inspector.color_clear_rects` strictly synchronized with rendered row coordinates!

### 6. Disjoint File Plan
- Single sequential track (`complex` band — cross-module coupling across `app.rs`, `inspector.rs`, `settings.rs`, `input.rs`, and TUI tests, plus shared `ColorSlot`/`GlobalColorSlot`/`format_symbol_display` contracts).

## Risks / Trade-offs

- **Existing tests expecting `TextCapture::SettingsDefaultSeparator` on `Enter` in Settings → Mitigation:** Update those specific tests to assert Symbol Picker modal open/apply/cancel behavior cleanly, while preserving all preset-stepping (`l`/`h`) assertions.
- **Stored PUA glyphs leaking into Inspector/Settings rows when `nerd_font == Off` → Mitigation:** Route every cap/separator/glyph readout through the PUA-safe display helper when `!app.resolved_nerd_font()`, and assert zero `U+E000..=U+F8FF` codepoints in `TestBackend` tests across `160x45`..`40x12`.
- **Increased row count in Settings scrolling at shorter viewports (`80x24`, `40x12`) → Mitigation:** `render_settings_window` already computes scroll bounds dynamically from `rows.len()`; verify navigation, scrolling, and hit rects across all canonical viewports.
