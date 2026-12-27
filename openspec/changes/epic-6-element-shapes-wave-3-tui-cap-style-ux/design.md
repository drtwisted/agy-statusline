# Design

## Context

Wave 1 built the `ThemePalette.surface`/`surface_alt`, `CapsuleFillMode`, `CapJoinMode`, cutout inversion, and chained Powerline rendering engine. Wave 2 delivered the reusable 17-entry curated Cap Shape catalog (`src/config/cap_shapes.rs`), surface-backed pilled and chained Powerline presets, and the top-level `agy-statusline caps` CLI subcommand.

Wave 3 brings the entire Element Shapes experience into the interactive Ratatui workbench TUI under `src/tui/`, adhering strictly to `tui-rounded-design-system` ("Option A Full Rounded + Soft Pills") and reusing `src/tui/style.rs` and `src/tui/icons.rs` primitives with zero square-bracket chrome and full `NerdFontMode::Off` PUA-free parity across `(160, 45)`..`(40, 12)`.

## Goals / Non-Goals

**Goals:**
- Expose `Element Shape`, `Capsule Fill` (`Auto | On | Off`), and `Cap Join` (`Standalone | Chained`) split-edge form controls in Settings (`src/tui/settings.rs`) right above `Start Cap` / `End Cap`.
- Provide an Option A rounded Element Shape Picker modal (`src/tui/shape_picker.rs`) opened from Settings `Element Shape` (`Enter`/click) with grouped browsing over `builtin_cap_shapes()`, a `Keep Spacing` switch, live non-destructive preview through `WorkbenchApp::effective_preview_config()`, and single undoable `HistoryStack` commit.
- Add a compact `Apply Mode` pill toggle (`This Edge` | `Mirror Pair` | `Cutout Both` | `Chained`) inside `SymbolPicker` when targeting `SymbolPickerTarget::GlobalCap`, enabling custom single-symbol shape creation with zero modal nesting.
- Remove the superseded `Powerline (E8)` read-only placeholder rows from `src/tui/settings.rs` and `src/tui/inspector.rs` (keeping `Gradient (E4)` and `Custom Command (D4)`).
- Surface `palette.surface` and `palette.surface_alt` swatches in the `Themes` detail pane while keeping compact 5-dot semantic accent swatches on preset list rows.
- Verify all interactions, mouse hit rects, responsive breakpoints `(160, 45)`..`(40, 12)`, and Nerd Font On/Off PUA-free parity via headless Ratatui `TestBackend` E2E tests.

**Non-Goals:**
- Implementing `Gradient (E4)` or `Custom Command (D4)` v2 slots.
- Modifying `src/tui/style.rs` or `src/tui/icons.rs` public exports (reuse existing 16 style primitives and 7 `TuiIcons` entrypoints so `docs_stay_synced_with_public_tui_design_system_helpers` stays green with zero doc drift).

## Decisions

### Decision 1: Dual inline stepper + Option A Element Shape Picker modal in Settings
- **Choice**: Add `SettingsRow::GlobalCapShape`, `SettingsRow::GlobalCapsuleFill`, and `SettingsRow::GlobalCapJoin` in `src/tui/settings.rs`:
  - `GlobalCapShape`: shows `‹ <detected recipe name or "Custom"> ›`; `h`/`l`/`Left`/`Right`/`+`/`-` steps inline through `builtin_cap_shapes()` (updating `config.globals` via `apply_cap_shape(..., keep_spacing: false)` as a single undoable edit); `Enter`/`Space`/click opens the dedicated Option A **Element Shape Picker modal** (`src/tui/shape_picker.rs`) layered cleanly over Settings while keeping `[4] Live Preview` visible!
  - Inside `ShapePickerModal`:
    - Uses `rounded_block`, `section_divider_line` for the 5 recipe groups (`Standalone Solids`, `Single-Symbol Cutouts`, `Chained Powerline`, `Outline Wraps`, `Reset`), `selected_row_line` (with `lift_selected_row_contrast` and nested `cap_bg: Some(Color::DarkGray)` pills), `semantic_switch_spans` for `Keep Spacing` (toggle via `s` or click), and fixed-slot `action_button_slot_spans` (`fixed_slot = true`) for `( Apply )` and `( Cancel )`.
    - Renders Nerd Font glyph preview (`start` / `end`) when `nerd_font == true` and `recipe.nf_off_preview` (zero BMP PUA!) when `nerd_font == false`.
    - Stages live preview in `WorkbenchApp::effective_preview_config()` whenever `shape_picker.open == true` without touching `self.config`; `( Apply )`/`Enter` commits 1 undoable edit via `mutate_config`; `( Cancel )`/`Esc`/close pill discards cleanly.
- **Rationale**: Combines 1-keystroke speed for power users with discoverable grouped visual browsing and live status-bar preview—without modifying `src/tui/style.rs` exports or crowding Settings rows.

### Decision 2: Compact `Apply Mode` toggle inside `SymbolPicker` for `GlobalCap`
- **Choice**: Add `SymbolApplyMode` (`ThisEdge` default, `MirrorPair`, `CutoutBoth`, `Chained`) to `SymbolPickerState` (`src/tui/symbol_picker.rs`). Render a compact 1-row Option A `Apply:` pill bar ONLY when `target` is `SymbolPickerTarget::GlobalCap { .. }` (cycled via `m` when not in `Search`/`Custom` text input, or clicked directly via recorded hit rects). In `effective_preview_config()` and `commit_symbol_picker()`:
  - `ThisEdge`: updates only `start_cap` or `end_cap` (exact existing behavior).
  - `MirrorPair`: sets `start_cap = Some(sym)` and `end_cap = Some(mirror_cap_str(sym))` (or reversed if opened on `End`: `start_cap = Some(mirror_cap_str(sym))`, `end_cap = Some(sym)`), `cap_join = Standalone`.
  - `CutoutBoth`: sets `start_cap = Some(sym)`, `end_cap = Some(sym)`, `cap_join = Standalone`.
  - `Chained`: sets `start_cap = None`, `end_cap = Some(sym)`, `cap_join = Chained`.
  - `( None )` / empty selection clears according to `ThisEdge` or clears both caps when in pair/cutout/chained mode.
- **Rationale**: Zero modal nesting, instant live staged preview in `[4] Live Preview`, and full custom-glyph flexibility beyond the 17 curated recipes.

### Decision 3: Remove superseded `Powerline (E8)` placeholder rows & show `Surface` swatches in Themes detail
- **Choice**:
  - Delete `V2GlobalSlot { label: "Powerline (E8)", .. }` from `src/tui/settings.rs` and `InspectorRow::V2Slot { label: "Powerline (E8)", .. }` from `src/tui/inspector.rs` (keeping `Gradient (E4)` and `Custom Command (D4)`).
  - In `src/tui/themes.rs`, keep the compact 5-dot semantic swatches on preset list rows unchanged (protecting `40x12`..`160x45` row width), and in the `Themes` detail pane render compact labeled `Surface` and `Surface Alt` swatch indicators whenever the selected preset's palette defines `surface` or `surface_alt` (using `icons.swatch_dot` / PUA-free fallback under Nerd Font Off).
- **Rationale**: Eliminates stale "Coming in v2" chrome while making Wave 1's elevated surface palette tokens visibly inspectable in `Themes`.

### Decision 4: Atomic Three-Phase Decomposition
Wave 3 decomposes into three sequential, independently verifiable Tier 3 phase handoffs preserving `<wave-prefix>` (`epic-6-element-shapes-wave-3`):

1. **`epic-6-element-shapes-wave-3-phase-1-settings-shape-controls-and-picker-modal`**:
   - Add `GlobalCapShape`, `GlobalCapsuleFill`, and `GlobalCapJoin` rows to `src/tui/settings.rs` and remove the stale `Powerline (E8)` placeholder row from Settings.
   - Create `src/tui/shape_picker.rs` (Option A rounded Element Shape Picker modal with grouped recipe list, `Keep Spacing` switch, fixed-slot `( Apply )`/`( Cancel )`, hit rects, and PUA-free Nerd Font Off rendering) and wire state, `effective_preview_config()`, keyboard/mouse routing, and single-undo commit across `src/tui/app.rs`, `src/tui/input.rs`, `src/tui/interaction.rs`, `src/tui/mod.rs`.
   - Update affected Settings tests and add unit tests in `src/tui/shape_picker.rs` and `src/tui/settings.rs`.
2. **`epic-6-element-shapes-wave-3-phase-2-symbol-picker-apply-mode-and-themes-surface`**:
   - Add `SymbolApplyMode` (`ThisEdge | MirrorPair | CutoutBoth | Chained`) pill bar to `src/tui/symbol_picker.rs` for `GlobalCap` targets, wiring live staged preview, single-undo commit, keyboard (`m`), and mouse hit rects across `src/tui/app.rs`, `src/tui/input.rs`, `src/tui/interaction.rs`.
   - Remove the stale `Powerline (E8)` placeholder row from `src/tui/inspector.rs`.
   - Add `Surface` / `Surface Alt` swatch indicators to the `Themes` detail pane in `src/tui/themes.rs` (preserving 5-dot list row swatches and PUA-free Nerd Font Off rendering).
   - Update affected Inspector/SymbolPicker/Themes unit tests.
3. **`epic-6-element-shapes-wave-3-phase-3-tui-cap-style-e2e-and-parity`**:
   - Add comprehensive headless Ratatui `TestBackend` E2E integration suite `tests/tui_cap_style.rs` (and update any pre-existing `tests/tui_*.rs` asserting the removed `Powerline (E8)` placeholder) covering Settings shape/fill/join rows, Element Shape Picker modal, `SymbolPicker` `GlobalCap` Apply Mode, `Themes` detail surface swatches, mouse hit-rect alignment, single-undo `HistoryStack` commits, zero square-bracket chrome, and Nerd Font On vs Off PUA-free parity across all 9 canonical sizes `(160, 45)`..`(40, 12)`.

## Risks / Trade-offs

- **Existing tests asserting `Powerline (E8)` text in `tests/tui_*.rs` or `src/tui/{settings,inspector}.rs`**: Removing `Powerline (E8)` will fail any legacy test explicitly asserting `"Powerline (E8)"`. *Mitigation*: Phases 1, 2, and 3 explicitly grep and update those assertions to verify `Element Shape`/`Cap Join` (in Settings) and remaining `Gradient (E4)`/`Custom Command (D4)` slots.
- **Tight modal heights `(40, 16)` and `(40, 12)` for `ShapePickerModal` and `SymbolPicker` with `Apply Mode` bar**: Extra header rows can squeeze list/grid height on `12`-row terminals. *Mitigation*: Scroll the grouped recipe list with `scroll_offset`, compact the `Apply Mode` bar cleanly when width is tight, keep fixed-slot footer buttons cleanly aligned, and verify all 9 canonical `TestBackend` sizes in Phase 3.
