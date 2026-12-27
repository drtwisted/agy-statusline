# Design

## Context

See `proposal.md` and `openspec/changes/epic-6-element-shapes-wave-3-tui-cap-style-ux/design.md`. Phases 1 and 2 implemented the Settings `Element Shape` / `Capsule Fill` / `Cap Join` controls, the Option A Element Shape Picker modal (`src/tui/shape_picker.rs`), `SymbolPicker` `GlobalCap` `Apply Mode`, `Powerline (E8)` placeholder cleanup, and `Themes` detail pane `Surface` / `Surface Alt` swatches. Phase 3 locks down the full user journey and Option A responsive / Nerd Font Off invariants in a dedicated headless Ratatui `TestBackend` E2E test suite (`tests/tui_cap_style.rs`), fixing any subtle edge-case hit-rect, PUA, or layout defect uncovered along the way.

## Goals / Non-Goals

**Goals:**
- Create `tests/tui_cap_style.rs` exercising end-to-end keyboard and mouse flows on `WorkbenchApp` + headless `TestBackend`:
  1. Settings `Element Shape`, `Capsule Fill`, and `Cap Join` inline stepping (keyboard & mouse clicks), immediate `[4] Live Preview` update, and `Ctrl+Z` / `Ctrl+Y` undo/redo.
  2. Element Shape Picker modal open from Settings (`Enter` & mouse click), scrolling across all 5 recipe categories, `Keep Spacing` switch toggle (keyboard `s` & click), live staged preview in `[4] Live Preview` without mutating `app.config`, `Esc` / `( Cancel )` / close pill zero-mutation discard, and `Enter` / `( Apply )` single-undo `HistoryStack` commit.
  3. `SymbolPicker` `GlobalCap` `Apply Mode` (`This Edge` | `Mirror Pair` | `Cutout Both` | `Chained`) cycling via `m` and mouse clicks on `apply_mode_rects`, live staged preview, single-undo commit, cancel isolation, and verification that non-`GlobalCap` targets hide the Apply Mode bar.
  4. `Themes` detail pane `Surface` / `Surface Alt` swatch rendering (and absence of `Powerline (E8)` in Settings & Inspector) plus orthogonal `pilled`/`powerline` × `Color` live preview.
  5. Full 9-size responsive matrix `(160, 45)`, `(120, 35)`, `(96, 24)`, `(80, 24)`, `(76, 24)`, `(75, 24)`, `(60, 20)`, `(40, 16)`, `(40, 12)` under BOTH `NerdFontMode::On` and `NerdFontMode::Off`, verifying zero panics, zero square-bracket chrome, exact non-overlapping hit rects inside their container bounds, and zero BMP PUA (`U+E000..=U+F8FF`) codepoints when Nerd Font is Off.
- If the 9-size matrix exposes any genuine hit-rect, overflow, or PUA bug in `src/tui/{shape_picker,symbol_picker,settings,themes}.rs`, fix it cleanly without changing `src/tui/style.rs` or `src/tui/icons.rs` exports.

**Non-Goals:**
- Adding new features or changing `src/tui/style.rs` / `src/tui/icons.rs` public exports.

## Decisions

### Decision 1: Dedicated `tests/tui_cap_style.rs` headless `TestBackend` E2E suite
- **Choice**: Mirror existing `tests/tui_symbol_picker_and_preview_modes.rs` and `tests/tui_theme_sharing.rs` helpers (`TestBackend::new(w, h)`, buffer cell inspection for zero `U+E000..=U+F8FF` and zero square-bracket chrome, pairwise rect non-overlap checks, and real `handle_key_event` / `handle_mouse_event` dispatch).
- **Rationale**: Keeps Epic 6 Wave 3 E2E coverage self-contained, fast, deterministic, and easy to maintain alongside existing TUI suites.

## Risks / Trade-offs

- **Tight viewports `(40, 16)` and `(40, 12)` exposing subtle rect overlaps or PUA leaks** → Mitigation: Run all 4 screens (Settings, Shape Picker modal, Symbol Picker `GlobalCap`, Themes) across all 9 canonical sizes × 2 Nerd Font modes and fix any real defect cleanly before ticking tasks.
