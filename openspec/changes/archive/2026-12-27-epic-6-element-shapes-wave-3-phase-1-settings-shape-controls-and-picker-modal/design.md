# Design

## Context

See `proposal.md` and `openspec/changes/epic-6-element-shapes-wave-3-tui-cap-style-ux/design.md`. Phase 1 adds the `Element Shape`, `Capsule Fill`, and `Cap Join` rows in `src/tui/settings.rs`, removes the stale `Powerline (E8)` placeholder from Settings, and introduces the Option A rounded Element Shape Picker modal (`src/tui/shape_picker.rs`) with live staged preview, `Keep Spacing` switch, mouse hit rects, and single undoable commit.

## Goals / Non-Goals

**Goals:**
- Add `SettingsRow::GlobalCapShape`, `SettingsRow::GlobalCapsuleFill`, and `SettingsRow::GlobalCapJoin` directly above `GlobalCap { Start }` in `src/tui/settings.rs` using `split_form_row_line`, `selected_row_line`, and `stepper_text`.
- Remove `V2GlobalSlot { label: "Powerline (E8)", .. }` from `src/tui/settings.rs` (keeping `Gradient (E4)`).
- Create `src/tui/shape_picker.rs` (`ShapePickerState`, `ShapePickerFooterFocus`, `ShapePickerRow`, `build_shape_picker_rows`, `render_shape_picker_modal`) reusing `src/tui/style.rs` and `src/tui/icons.rs` primitives (`rounded_block`, `section_divider_line`, `selected_row_line`, `soft_pill_spans_on_bg`, `semantic_switch_spans`, `action_button_slot_spans`, `TuiIcons`) without modifying `src/tui/style.rs` or `src/tui/icons.rs` exports.
- Wire `shape_picker: ShapePickerState` into `WorkbenchApp` (`src/tui/app.rs`), `effective_preview_config()`, modal priority/keyboard routing (`src/tui/input.rs`), mouse hit rects (`src/tui/interaction.rs`), and frame rendering (`src/tui/mod.rs` / `src/tui/chrome.rs` overlay rendering order).
- Ensure zero square-bracket chrome, aligned hit rects across `(160, 45)`..`(40, 12)`, and zero BMP PUA (`U+E000..=U+F8FF`) codepoints under `NerdFontMode::Off`.

**Non-Goals:**
- `SymbolPicker` `GlobalCap` Apply Mode toggle, Inspector `Powerline (E8)` removal, or `Themes` detail pane surface swatches (Phase 2).
- Dedicated cross-screen `tests/tui_cap_style.rs` 9-size E2E matrix (Phase 3), though any existing `tests/tui_*.rs` asserting `Powerline (E8)` in Settings must be updated cleanly in Phase 1 so `cargo test` passes green.

## Decisions

### Decision 1: Modal priority and live staged preview for `ShapePickerState`
- **Choice**: Add `pub shape_picker: ShapePickerState` on `WorkbenchApp` alongside `symbol_picker` and `color_picker`. Treat `shape_picker.open` as a top-level modal overlay above Settings (with `[4] Live Preview` still visible underneath on standard heights, matching `symbol_picker` and `color_picker`). In `WorkbenchApp::effective_preview_config()`: when `self.shape_picker.open` is `true`, clone `self.config` and apply the currently highlighted `CapShapeRecipe` via `apply_cap_shape(&mut cfg.globals, recipe, self.shape_picker.keep_spacing)` without mutating `self.config` or `HistoryStack`.
- **Rationale**: Reuses the exact proven staged-preview and modal-isolation architecture of `ColorPickerState` and `SymbolPickerState`.

### Decision 2: Inline stepping vs modal opening on `SettingsRow::GlobalCapShape`
- **Choice**: On `SettingsRow::GlobalCapShape`:
  - `h`/`l`/`Left`/`Right`/`+`/`-` (or split-click on `‹` / `›` stepper halves) cycles immediately across `builtin_cap_shapes()` via `apply_cap_shape(&mut cfg.globals, next_recipe, false)` inside a single undoable `mutate_config` call.
  - `Enter` / `Space` (or clicking the center label/body of the row) opens `ShapePickerModal` pre-selected on `detect_cap_shape(&app.config.globals)` (defaulting to `"pill"` if custom).
- **Rationale**: Zero-friction 1-keystroke cycling plus rich visual browsing when desired.

## Risks / Trade-offs

- **Existing Settings tests referencing row counts or `Powerline (E8)`** → Mitigation: Update Settings unit/integration tests that explicitly asserted `"Powerline (E8)"` in Settings to verify `Element Shape` / `Capsule Fill` / `Cap Join` and remaining `Gradient (E4)`.
