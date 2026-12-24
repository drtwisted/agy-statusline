# Design

## Context

Phase 1 delivered pure color math, WCAG 2.1 contrast calculation, and `ColorPickerState` in `src/tui/color_picker.rs`. Phase 2 renders the Option A rounded 3-tab Visual Color Picker modal, adds non-destructive live preview staging via `WorkbenchApp::effective_preview_config()`, and implements complete keyboard/mouse/scroll trapping in `src/tui/input.rs` so Phase 3 can simply collapse Inspector and Settings color controls onto `app.open_color_picker(...)`.

## Goals / Non-Goals

**Goals:**
- Render `ColorPickerState` cleanly with `src/tui/style.rs` primitives (`rounded_block`, `soft_pill_spans`, `action_pill_span`, `section_divider_line`, `stepper_text`) across `160x45`, `120x35`, `80x24`, `60x20`, and `40x12`.
- Keep `[4] Live Preview` updating instantaneously on every navigation step via `color_picker.staged_preview: Option<Config>` inside `effective_preview_config(&self) -> &Config`, with zero dirty/undo side effects until explicit `Apply` or `Inherit`.
- Support full keyboard + mouse parity across `Swatches`, `256 Grid`, `Truecolor` (`▀` S×L canvas + Hue bar), and global `#` quick-hex capture.

**Non-Goals:**
- Replacing the existing 3-row color steppers in `src/tui/inspector.rs` and `src/tui/settings.rs` (owned by Phase 3).

## Architecture

### 1. Modal Geometry & Hit Rects (`src/tui/color_picker.rs`)
- Add `pub struct ColorPickerLayoutRects` (or fields on `ColorPickerState`) tracking:
  - `window_rect: Rect`, `close_button_rect: Rect`
  - `tab_rects: [(ColorPickerTab, Rect); 3]`
  - `swatch_rects: Vec<(usize, usize, Rect)>` (`group_idx`, `item_idx`, clickable chip rect)
  - `grid_cell_rects: Vec<(u8, Rect)>` (`ansi256_index`, clickable cell rect)
  - `sl_canvas_rect: Rect` (2D half-block `▀` canvas; clicking `(x, y)` maps linearly to `s = 0..=100`, `l = 100..=0`)
  - `hue_slider_rect: Rect` (1-row horizontal rainbow bar; clicking `x` maps linearly to `h = 0..360`)
  - `apply_rect: Rect`, `inherit_rect: Rect`, `cancel_rect: Rect`, `hex_trigger_rect: Rect`
- **Adaptive modal framing (`compute_picker_modal_rect(frame_area, middle_area)`):**
  - If `middle_area.height >= 12`: anchor centered inside `middle_area`, width `middle_area.width.min(84)`, height `middle_area.height.min(20).max(12)` (keeping `[4] Live Preview` completely uncovered below).
  - If `middle_area.height < 12`: expand over `frame_area` (`width = frame_area.width.min(84)`, `height = frame_area.height.min(18)`), using compact tab labels (`Swatches`, `256`, `RGB`) and a compact footer so `40x12` renders with zero panic or clipping.
- **Tab Bodies:**
  - `Swatches`: renders `Active Theme Palette` (if non-empty), `Basic 16 ANSI` (Standard 0–7 + Bright 8–15), and `Curated Accents` as colored `● <label>` soft chips; selected swatch uses reverse/cyan highlight border.
  - `256 Grid`: renders `System 0–15` (1 row), `6×36 Cube 16–231` (6 rows × 36 cols: 2-cell wide `██` when `inner_w >= 78`, 1-cell `█` below `78`), and `Grayscale 232–255` (1 row); active cursor cell shows a high-contrast marker (`◆`/`◈` or contrasting fg/bg).
  - `Truecolor`: renders 2D `▀` half-block S×L spectrum (top half = upper lightness row, bottom half = lower lightness row, marking active `(s, l)` cell clearly), 1-row rainbow Hue slider (`█` cells with `▲`/`◆` marker), and live `H: 217°  S: 92%  L: 76%   R: 137  G: 180  B: 250` readout (`Tab` or `Space` or clicking toggles `TruecolorFocus::CanvasSL` vs `HueSlider`; `Shift+Arrow` / uppercase `H`/`J`/`K`/`L` steps `±1°`/`±1%`, unshifted steps `±5°`/`±5%`).
- **Persistent Footer (2 rows when height permits, compact 1–2 rows at `40x12`):**
  - Row 1: live swatch block (`██` styled with staged color at active `ResolvedColorLevel`), label/hex (`#89b4fa` / `ANSI 117` / `BrightCyan` / `Inherit`), WCAG contrast readout (`Aa 7.4:1 AAA (vs theme)`), and optional `downsampling_notice` (`↓ Basic16: BrightBlue` / `NO_COLOR active`). When `hex_input_active`, displays `#<buffer>_` (and inline error in `Color::LightRed` if present).
  - Row 2: clickable `( # Hex )`, `( ✓ Apply )`, `( ○ Inherit )`, `( × Cancel )` soft pills.

### 2. Live Preview Staging & Single-Undo Wiring (`src/tui/app.rs`, `src/tui/chrome.rs`, `src/tui/input.rs`)
- Add `pub staged_preview: Option<Config>` on `ColorPickerState` and `pub color_picker: ColorPickerState` on `WorkbenchApp`.
- Add `WorkbenchApp` methods:
  - `pub fn open_color_picker(&mut self, target: ColorPickerTarget, current: Option<ColorSpec>)`: opens `self.color_picker` with active theme palette (`self.active_theme_palette()`) and `self.resolved_color_level()`, then calls `self.refresh_color_picker_preview()`.
  - `pub fn refresh_color_picker_preview(&mut self)`: clones `self.config`, applies `self.color_picker.staged_color` to `target` (Inspector target widget `fg`/`bg`/`options[key]` or Settings `globals.fg`/`globals.bg`), stores it in `self.color_picker.staged_preview`, and triggers `self.refresh_previews()`.
  - `pub fn apply_color_picker(&mut self)`: captures `(target, staged_color)`, closes picker & clears `staged_preview`, and if `staged_color != original_color`, applies it via ONE `self.mutate_config(...)` call (pushing exactly one undo snapshot!).
  - `pub fn inherit_color_picker(&mut self)`: sets `staged_color = None` and applies via `apply_color_picker()` (or directly commits `None` as a single undoable edit if original was `Some`).
  - `pub fn cancel_color_picker(&mut self)`: closes picker, clears `staged_preview`, and calls `self.refresh_previews()` so `[4] Live Preview` reverts immediately with zero undo entries and unchanged `is_dirty()`.
  - `pub fn color_picker_reference_colors(&self) -> (Option<ColorSpec>, Option<ColorSpec>, Option<ColorSpec>)`: returns `(explicit_opposite, global_opposite, theme_opposite)` for WCAG evaluation.
- In `effective_preview_config_ref(...)`: check `color_picker.open && color_picker.staged_preview.is_some()` first so live color changes always preview on `[4] Live Preview` even when opened on top of Settings!
- In `src/tui/chrome.rs`: render `render_color_picker_modal(frame, app, layout.area, layout.middle_area)` after `settings` and `welcome`, and before `dialogs`.
- In `src/tui/input.rs`: route key and mouse events to `handle_color_picker_key` / `handle_color_picker_mouse` right after `dialogs` and BEFORE `welcome`, `settings`, and main workspace! When `hex_input_active`, capture printable characters, `Backspace`, `Enter`, and `Esc` without letting any global hotkeys (`q`, `1`–`4`, `,`, `?`) fire.
