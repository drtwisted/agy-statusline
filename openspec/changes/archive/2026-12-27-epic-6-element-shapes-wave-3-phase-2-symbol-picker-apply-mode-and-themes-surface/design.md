# Design

## Context

See `proposal.md` and `openspec/changes/epic-6-element-shapes-wave-3-tui-cap-style-ux/design.md`. Phase 1 landed the Settings `Element Shape` / `Capsule Fill` / `Cap Join` controls and Option A Shape Picker modal. Phase 2 adds `SymbolApplyMode` inside `SymbolPicker` for `GlobalCap` targets, removes the superseded `Powerline (E8)` placeholder from `src/tui/inspector.rs`, and adds `Surface` / `Surface Alt` swatch indicators to the `Themes` detail pane in `src/tui/themes.rs`.

## Goals / Non-Goals

**Goals:**
- Add `SymbolApplyMode` (`ThisEdge` default, `MirrorPair`, `CutoutBoth`, `Chained`) to `src/tui/symbol_picker.rs` (re-exported from `src/tui/mod.rs`), rendering a compact Option A tight-pill `Apply:` toggle row ONLY when `target` is `SymbolPickerTarget::GlobalCap { .. }` with recorded mouse hit rects and zero BMP PUA when Nerd Font is Off.
- Wire `SymbolApplyMode` into `WorkbenchApp::effective_preview_config()` and `commit_symbol_picker()` (`src/tui/app.rs`), keyboard cycling (`m` outside `Search`/`Custom` input in `src/tui/input.rs`), and click hit testing (`src/tui/input.rs` / `src/tui/symbol_picker.rs`).
- Remove the superseded `Powerline (E8)` placeholder row from `src/tui/inspector.rs` (keeping `Gradient (E4)` and `Custom Command (D4)`), updating any unit or integration tests expecting that removed placeholder.
- Add labeled `Surface` and `Surface Alt` color swatch indicators in the `Themes` detail pane (`src/tui/themes.rs`) whenever the highlighted preset's palette defines `surface` or `surface_alt`, keeping preset list rows on compact 5-dot semantic swatches and preserving `NerdFontMode::Off` PUA-free output.
- Do NOT modify `src/tui/style.rs` or `src/tui/icons.rs` exports.

**Non-Goals:**
- Full 9-size cross-screen E2E test suite `tests/tui_cap_style.rs` (Phase 3).

## Decisions

### Decision 1: `SymbolApplyMode` compact pill bar & hit rects inside `SymbolPicker`
- **Choice**: Store `pub apply_mode: SymbolApplyMode` and `pub apply_mode_rects: Vec<(SymbolApplyMode, Rect)>` on `SymbolPickerState` (resetting `apply_mode = SymbolApplyMode::ThisEdge` on every `open_symbol_picker`). When `matches!(target, Some(SymbolPickerTarget::GlobalCap { .. }))`:
  - Render a 1-row bar `Apply: <pills>` using `soft_pill_spans` (compact labels `Edge` / `Mirror` / `Cutout` / `Chain` when narrow `< 54` cols, full labels `This Edge` / `Mirror Pair` / `Cutout Both` / `Chained` when wider) so all 4 pills fit cleanly with zero overlap even down to `40x12`.
  - Pressing `m` in `SymbolPickerInputMode::Browse` cycles `apply_mode.next()`, and clicking any pill selects that mode directly.
  - Shared helper `apply_global_cap_with_mode(globals, side, staged, mode)`:
    - `ThisEdge`: sets only `side` (`start_cap` or `end_cap`).
    - `MirrorPair`: if `Some(sym)` -> sets `(sym, mirror_cap_str(sym))` when `side == Start` (or `(mirror_cap_str(sym), sym)` when `side == End`) and `cap_join = CapJoinMode::Standalone`; if `None` -> clears both caps.
    - `CutoutBoth`: if `Some(sym)` -> sets `(sym, sym)` and `cap_join = CapJoinMode::Standalone`; if `None` -> clears both caps.
    - `Chained`: if `Some(sym)` -> sets `start_cap = None`, `end_cap = Some(sym)`, `cap_join = CapJoinMode::Chained`; if `None` -> clears both caps and sets `cap_join = CapJoinMode::Standalone`.
- **Rationale**: One shared helper guarantees `effective_preview_config()` and `commit_symbol_picker()` can never diverge!

### Decision 2: `Surface` / `Surface Alt` swatches in `Themes` detail pane
- **Choice**: In `src/tui/themes.rs`'s detail pane rendering, when the highlighted preset has `visual_globals.palette` with `surface.is_some() || surface_alt.is_some()`, render a compact swatch line using `icons.swatch_dot` (PUA-free `●` when Nerd Font Off) colored via `color_spec_to_ratatui` (e.g., `Surface: ● #313244  Alt: ● #45475a` or compact `Surface ●  Alt ●` on narrow widths) without modifying the 5-dot preset list rows.
- **Rationale**: Zero horizontal pressure on list rows while making Wave 1's elevated palette surfaces immediately visible in `Themes`.

## Risks / Trade-offs

- **Existing tests asserting `Powerline (E8)` in Inspector (`src/tui/inspector.rs` or `tests/tui_*.rs`)** → Mitigation: Grep and update any test explicitly asserting `"Powerline (E8)"` in Inspector so `cargo test` passes completely green.
