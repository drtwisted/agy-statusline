# Design

## Context

See `proposal.md` and parent Epic 3 design (`openspec/changes/epic-3-ux-and-agents/design.md`). Wave 2 delivered the shared UTF-8 **Option A Full Rounded + Soft Pills** primitive library (`src/tui/style.rs`, `src/tui/icons.rs`) and separated `[4] Live Preview` dock. Wave 3 builds directly on those primitives to replace the verbose 3-row linear color steppers in both Property Inspector (`src/tui/inspector.rs`) and Settings (`src/tui/settings.rs`) with single compact swatch rows wired to a shared 3-tab Rounded Visual Color Picker modal (`src/tui/color_picker.rs`). All five open design questions from `proposal.md` were resolved during Tier 2 exploration (`D-001`–`D-004`).

## Goals / Non-Goals

**Goals:**
- Provide a reusable, zero-unsafe, pure-Rust `src/tui/color_picker.rs` module implementing lossless RGB/HSL math, WCAG 2.1 contrast calculation, 3-tab picker state (`Swatches`, `256 Grid`, `Truecolor`), Option A rounded modal rendering, and full keyboard/mouse hit-testing.
- Keep `[4] Live Preview` updating in real time while navigating inside the modal without polluting undo history until `Apply` / `Inherit`, reverting cleanly on `Esc` / `Cancel`.
- Collapse every 3-row color control in Property Inspector (`fg`, `bg`, `OptionKind::Color`) and Settings (`globals.fg`, `globals.bg`) into a single compact swatch row with one-key/click open and direct `×` / `Backspace` clear.
- Preserve responsive, zero-overlap rendering across `160x45`, `120x35`, `80x24`, `60x20`, and `40x12` under `Truecolor`, `Ansi256`, `Basic16`, and `None` color levels.

**Non-Goals:**
- Changing `schemaVersion: 1` or `ColorSpec` JSON serialization format (`Basic`, `Ansi256`, `Rgb`).
- Adding v2 gradient (`E4`) multi-stop pickers (remains a read-only v2 placeholder).
- Persisting picker tab preference to disk (initial tab is derived deterministically from active `ColorSpec` + `ResolvedColorLevel`).

## Decisions

### 1. Responsive `6×36` xterm-256 Cube Layout (`D-001`)
- **Decision:** Render the `256 Grid` tab in three stacked bands:
  1. **System `0..=15`**: 1 row of 16 cells (2-cell wide when `inner_w >= 36`, 1-cell compact below).
  2. **`6×6×6` Color Cube `16..=231`**: **6 rows × 36 columns** (six `6×6` green×blue blocks arranged left-to-right by red slice `r = 0..5`, row `g = 0..5`, col `r*6 + b`, index = `16 + 36*r + 6*g + b`). Use **2-cell wide swatches (`██`, 72 cols total)** when `inner_w >= 78`, automatically compacting to **1-cell wide swatches (`█`, 36 cols total)** when `inner_w < 78`.
  3. **Grayscale `232..=255`**: 1 row of 24 cells (2-cell wide = 48 cols when `inner_w >= 52`, 1-cell compact = 24 cols below).
- **Rationale:** Fits all 256 indices plus modal header/tabs/footer inside `80x24` (`inner_h = 16`) with zero vertical scrolling while giving generous 2-cell click targets on MediumSplit (`120x35`) and WideSplit (`160x45`).
- **Alternatives considered:** `12×18` (3×2 blocks of 2-cell swatches = 38 cols × 12 rows) — forces vertical scrolling at `80x24`.

### 2. Canonical RGB Shadow + `±5°`/`±5%` Default and `Shift` `±1°`/`±1%` Fine HSL Steps (`D-002`)
- **Decision:** Store `truecolor_rgb: (u8, u8, u8)` alongside `hsl: (f32, f32, f32)` (`h: 0.0..360.0`, `s: 0.0..100.0`, `l: 0.0..100.0`) and `hsl_dirty: bool`.
  - Opening an existing `ColorSpec::Rgb { r, g, b }` initializes `truecolor_rgb = (r, g, b)`, computes initial `(h, s, l)`, and sets `hsl_dirty = false`. Until the user modifies H, S, or L, `staged_color()` returns `ColorSpec::Rgb` from `truecolor_rgb` directly — guaranteeing **zero round-trip drift**.
  - On the 2D `S×L` canvas (`▀` half-blocks packing 2 lightness rows per terminal cell) and Hue slider: unshifted arrow/`hjkl` keys step Saturation/Lightness by `±5%` and Hue by `±5°`; `Shift+Arrow` (or `H`/`J`/`K`/`L`) steps by `±1%` / `±1°` for exact fine tuning.
  - Pressing `#` from **any tab** activates inline `#RRGGBB` quick-hex capture in the modal footer; `Enter` parses `#RRGGBB` (or 6-digit hex), sets `truecolor_rgb`, syncs `(h, s, l)`, sets `hsl_dirty = false`, and updates staged preview immediately (invalid hex shows inline error without mutating staged color or closing modal).
- **Rationale:** Fast keyboard exploration without sacrificing exact hex preservation or 1-unit precision.
- **Alternatives considered:** `±1°`/`±1%` default with `Shift` coarse (`±15°`/`±10%`) — slower for typical palette browsing.

### 3. Adaptive Viewport Framing Down to `40x12` (`D-003`)
- **Decision:** Compute the modal `Rect` from `(frame_area, middle_area)`:
  - When `middle_area.height >= 12` (covers `160x45`, `120x35`, `80x24`, `60x20`): anchor centered inside `middle_area` (up to `84` cols wide, height up to `middle_area.height`), keeping `[4] Live Preview` completely uncovered below the modal so users see real-time status bar changes.
  - When `middle_area.height < 12` (e.g., `40x12` where `middle_area.height == 6`): expand the modal over `frame_area` (compact tab pills `Swatches · 256 · RGB`, scrollable/compact body, and inline live swatch readout in the footer) so every tab and action remains usable with zero panic or overlap.
- **Rationale:** Keeps live preview visible across all normal/narrow sizes while preventing unusable 4-row clips at `40x12`.
- **Alternatives considered:** Always confining to `middle_area` — leaves only 4 inner rows at `40x12`, making 256 Grid and Truecolor unusable.

### 4. Cascaded WCAG Contrast Baseline & Non-Blocking Low-Color Downsampling (`D-004`)
- **Decision:**
  - **WCAG 2.1 contrast ratio** (`(L1 + 0.05) / (L2 + 0.05)`): resolve the opposite reference color cleanly:
    - When editing a foreground slot (`WidgetFg`, `OptionColor`, `GlobalFg`): resolve reference background as `widget.bg` (if widget slot) -> `config.globals.bg` -> `active_theme_palette.bg` (labeled `vs theme`) -> assumed dark terminal baseline `#1e1e2e` (labeled `vs ~dark`).
    - When editing a background slot (`WidgetBg`, `GlobalBg`): resolve reference foreground as `widget.fg` (if widget slot) -> `config.globals.fg` -> `active_theme_palette.fg` (labeled `vs theme`) -> assumed light terminal baseline `#cdd6f4` (labeled `vs ~light`).
    - Display compact badge: `Aa 7.4:1 AAA` (`>= 7.0`, green), `Aa 4.8:1 AA` (`>= 4.5`, green/cyan), `Aa 3.2:1 LG` (`>= 3.0`, yellow), or `Aa 1.8:1 LOW` (`< 3.0`, light red) + source label (`vs bg`, `vs theme`, `vs ~dark`, `vs ~light`).
  - **Low-color terminals (`Basic16` / `None`):**
    - Initial tab selection: if resolved level is `Basic16` or `None`, default initial tab to `Swatches`; otherwise select `Truecolor` for existing `Rgb`, `Grid256` for existing `Ansi256`, and `Swatches` for `Basic` or `None`.
    - Keep `256 Grid` and `Truecolor` freely browsable even on `Basic16`/`None` (users often author portable configs for other hosts), and render a compact footer downsampling readout using `render::color::downsample_color` (`↓ Basic16: Cyan` when downsampled, or `NO_COLOR active` when `ResolvedColorLevel::None`).
- **Rationale:** Meaningful contrast feedback even on transparent terminals and non-blocking portable config authoring with transparent downsampling visibility.

### 5. Atomic Three-Phase Decomposition (`D-005`)
Wave 3 decomposes into three sequential, independently testable Tier 3 phase handoffs carrying the full parent wave prefix (`epic-3-ux-and-agents-wave-3`):

| Phase | Change Name | Scope & Ownership | Verification |
|---|---|---|---|
| **Phase 1** | `epic-3-ux-and-agents-wave-3-phase-1-color-math-and-picker-state` | New `src/tui/color_picker.rs` (pure RGB↔HSL lossless shadow math, WCAG 2.1 luminance & contrast ratio + reference cascade, `ColorSpec`→RGB helper, `ColorPickerTab`/`ColorPickerTarget`/`ColorPickerState`, `Swatches` groups, `6×36` 256-grid cursor nav, `Truecolor` HSL/RGB/Hex state + `#` quick-hex parser) + `src/tui/mod.rs` module export + comprehensive unit tests | `cargo test --lib tui::color_picker` & `cargo clippy --all-targets -- -D warnings` |
| **Phase 2** | `epic-3-ux-and-agents-wave-3-phase-2-picker-modal-rendering-and-input` | `render_color_picker_modal` in `src/tui/color_picker.rs` (Option A rounded modal, 3 tabs with `▀` half-block S×L canvas, Hue bar, responsive `6×36` 256-grid, persistent WCAG/downsample/action footer, adaptive `middle_area` vs full-frame anchor), plus `WorkbenchApp.color_picker`, non-destructive live-preview override on `[4]`, single-undo commit/revert, and modal key/mouse trapping in `src/tui/app.rs`, `src/tui/chrome.rs`, `src/tui/input.rs`, `src/tui/mod.rs` | `cargo test --lib tui::color_picker`, `cargo test --lib tui::chrome`, `cargo test --lib tui::input`, `cargo clippy --all-targets -- -D warnings` |
| **Phase 3** | `epic-3-ux-and-agents-wave-3-phase-3-inspector-settings-integration-and-e2e` | Collapse 3-row color steppers in `src/tui/inspector.rs` (`ColorRow { slot, label }`) and `src/tui/settings.rs` (`GlobalColorRow { slot }`) into single compact rounded swatch rows (`● <val>  ( Pick )  ( × )`) with direct `Backspace`/`Delete`/click-`×` clear and picker open, wire `src/tui/input.rs`, and update/expand full integration & E2E tests (`tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_settings_window.rs`, `tests/tui_e2e_workbench.rs`) across `40x12`..`160x45` and all `ColorLevel`s | `cargo test` & `cargo clippy --all-targets -- -D warnings` |

## Risks / Trade-offs

- **Live-preview mutation without polluting undo history** -> `WorkbenchApp::effective_preview_config()` already builds an ephemeral preview `Config` for `[Themes]` staging! Applying `app.color_picker`'s staged color inside `effective_preview_config()` guarantees `[4] Live Preview` updates instantaneously on every keypress/click while leaving `app.config`, `is_dirty()`, and `undo_stack` 100% untouched until explicit `Apply` or `Inherit`!
- **Settings modal open underneath Color Picker modal** -> `render_chrome` renders `color_picker` *after* `settings` and `welcome` (and before `dialogs`), and `input.rs` routes all key/mouse/scroll events to `color_picker` first when `app.color_picker.open` is true, so closing the Color Picker returns cleanly to the open Settings window with focus intact.
- **Existing tests referencing `ColorMode` / `ColorValue` / `ColorClear` / `GlobalColorMode`** -> Phase 3 cleanly migrates all Inspector and Settings unit/integration/E2E tests to the single-row swatch control + Visual Color Picker modal flows without weakening any behavioral assertions (16-color, 256-color, truecolor `#RRGGBB`, invalid hex error, clear to `None`, undo/redo).
