# Design

## Context

Phase 1 of `epic-3-ux-and-agents-wave-3-visual-color-picker` builds the pure, headless-testable foundation in `src/tui/color_picker.rs` (exported via `src/tui/mod.rs`) without touching `app.rs`, `chrome.rs`, `input.rs`, `inspector.rs`, or `settings.rs` yet. Phase 2 will add Ratatui rendering and live-preview wiring on top of these exact data structures.

## Goals / Non-Goals

**Goals:**
- Pure, zero-unsafe color math (`color_spec_to_rgb`, `rgb_to_hsl`, `hsl_to_rgb`, WCAG 2.1 `relative_luminance`, `contrast_ratio`, `ContrastGrade`, `ContrastSource`, `evaluate_contrast`).
- Complete 3-tab `ColorPickerState` supporting `Swatches`, `Grid256` (`System 0..=15`, `6×36` cube `16..=231`, `Grayscale 232..=255`), and `Truecolor` (`truecolor_rgb` shadow + `hsl_dirty` + `±5`/`±1` steps + `#` quick-hex capture).
- Capability-aware initial tab selection and `downsample_color` notice formatting.
- Exhaustive unit tests in `src/tui/color_picker.rs` with zero clippy warnings (`--all-targets -- -D warnings`).

**Non-Goals:**
- Ratatui rendering (`render_color_picker_modal`) or hit-rect calculation (owned by Phase 2).
- Wiring into `WorkbenchApp`, `chrome.rs`, `input.rs`, `inspector.rs`, or `settings.rs` (owned by Phases 2 and 3).

## Key Types & Contracts (`src/tui/color_picker.rs`)

- **Constants:**
  - `ASSUMED_DARK_BG_RGB: (u8, u8, u8) = (0x1e, 0x1e, 0x2e)`
  - `ASSUMED_LIGHT_FG_RGB: (u8, u8, u8) = (0xcd, 0xd6, 0xf4)`
- **Math & Contrast:**
  - `pub fn basic_color_to_rgb(color: BasicColor) -> (u8, u8, u8)` (matches `render::color::BASIC16_PALETTE`)
  - `pub fn color_spec_to_rgb(color: ColorSpec) -> (u8, u8, u8)` (reuses `render::color::ansi256_to_rgb`)
  - `pub fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32)` (`h in [0.0, 360.0)`, `s in [0.0, 100.0]`, `l in [0.0, 100.0]`)
  - `pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8)`
  - `pub fn relative_luminance(rgb: (u8, u8, u8)) -> f32` (WCAG 2.1 sRGB linearization)
  - `pub fn contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f32`
  - `pub enum ContrastGrade { Aaa, Aa, Large, Low }` + `label()` (`"AAA"`, `"AA"`, `"LG"`, `"LOW"`)
  - `pub enum ContrastSource { ExplicitBg, ExplicitFg, ThemePalette, AssumedDark, AssumedLight }` + `label()` (`"vs bg"`, `"vs fg"`, `"vs theme"`, `"vs ~dark"`, `"vs ~light"`)
  - `pub struct ContrastReadout { pub ratio: f32, pub grade: ContrastGrade, pub source: ContrastSource, pub reference_rgb: (u8, u8, u8) }`
  - `pub fn resolve_reference_color(editing_bg: bool, explicit_opposite: Option<ColorSpec>, global_opposite: Option<ColorSpec>, theme_opposite: Option<ColorSpec>) -> ((u8, u8, u8), ContrastSource)`
  - `pub fn evaluate_contrast(staged: ColorSpec, editing_bg: bool, explicit_opposite: Option<ColorSpec>, global_opposite: Option<ColorSpec>, theme_opposite: Option<ColorSpec>) -> ContrastReadout`
  - `pub fn parse_quick_hex(raw: &str) -> Result<ColorSpec, String>` (accepts `#RRGGBB` or `RRGGBB`, trims whitespace, clear error message)
  - `pub fn format_color_spec_label(color: Option<ColorSpec>) -> String` (e.g., `"Inherit"`, `"BrightCyan"`, `"ANSI 196"`, `"#89b4fa"`)
  - `pub fn downsampling_notice(staged: Option<ColorSpec>, level: ResolvedColorLevel) -> Option<String>` (`None` on `Truecolor` or when `downsample_color` equals `staged`; `"NO_COLOR active"` on `ResolvedColorLevel::None`; `"↓ Basic16: <name>"` or `"↓ 256: <idx>"` when downsampled)
- **State Machine:**
  - `pub enum ColorPickerTab { Swatches, Grid256, Truecolor }` (`ALL`, `label()`, `compact_label()`, `next()`, `prev()`)
  - `pub enum ColorPickerTarget { Inspector { slot: ColorSlot, title: String }, Settings { slot: GlobalColorSlot, title: String } }` (`is_bg()`, `title()`)
  - `pub struct SwatchItem { pub label: String, pub color: ColorSpec }`
  - `pub struct SwatchGroup { pub title: &'static str, pub items: Vec<SwatchItem> }`
  - `pub enum Grid256Row { System(u8), Cube { row: u8, col: u8 }, Grayscale(u8) }` + `grid256_index(row_kind) -> u8` + `grid256_from_index(idx: u8) -> Grid256Row` (cube formula: `r = col / 6`, `b = col % 6`, `g = row`, `idx = 16 + 36*r + 6*g + b`)
  - `pub enum TruecolorFocus { CanvasSL, HueSlider }`
  - `pub struct ColorPickerState` with `open`, `target`, `active_tab`, `original_color`, `staged_color`, `swatch_groups`, `swatch_group_idx`, `swatch_item_idx`, `grid_cursor: u8`, `truecolor_rgb: (u8, u8, u8)`, `hsl: (f32, f32, f32)`, `hsl_dirty: bool`, `truecolor_focus: TruecolorFocus`, `hex_input_active: bool`, `hex_buffer: String`, `hex_error: Option<String>`, plus clean methods:
    - `open(target, current_color, palette: Option<&ThemePalette>, level: ResolvedColorLevel)`
    - `close()`, `set_tab(tab)`, `select_color(color)`
    - `move_swatch(dx, dy)`, `select_swatch(group, item)`
    - `move_grid256(dx, dy)`, `select_grid256(index)`
    - `step_truecolor_sl(ds_steps, dl_steps, fine)`, `step_truecolor_hue(dh_steps, fine)`, `set_truecolor_sl(s, l)`, `set_truecolor_hue(h)`
    - `begin_hex_input()`, `push_hex_char(ch)`, `pop_hex_char()`, `cancel_hex_input()`, `commit_hex_input() -> bool`
    - `select_inherit()`
- Notice: Phase 1 keeps all fields/methods public (`pub`) and cleanly documented (no dead-code warnings under `cargo clippy --all-targets -- -D warnings` since `src/tui/mod.rs` exports `pub mod color_picker` and `lib.rs` exports `pub mod tui`!).
