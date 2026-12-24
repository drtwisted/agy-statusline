# Proposal

## Why

Before migrating all eight TUI workbench screens and modals to the **Option A Full Rounded + Soft Pills** UTF-8 aesthetic (and before Wave 3 adds the rounded Color Picker modal), the TUI needs a single shared set of style and glyph primitives for `BorderType::Rounded` blocks, soft pill chips (with optional Nerd Font rounded caps), color-coded semantic switches (`(─●)`/`(○─)` + `U+F205`/`U+F204`), check-circles (`◉`/`○` + `U+F058`/`U+F10C`), and tri-state `◐` `Inherit` indicators.

## What Changes

- **`src/tui/icons.rs`**:
  - Extend `TuiIcons` with `toggle_on`, `toggle_off`, `tri_inherit`, `pill_left`, and `pill_right` fields.
  - Update `TuiIcons::for_nerd_font(false)` to the standard UTF-8 rounded baseline (`toggle_on: "(─●)"`, `toggle_off: "(○─)"`, `checked: "◉"`, `unchecked: "○"`, `tri_inherit: "◐"`, `search: "⌕"`, `swatch_dot: "●"`, `pointer: "▸"`, `status_ok: "● OK"`, `status_warn: "▲ WARN"`, `status_error: "× ERR"`, `pill_left: ""`, `pill_right: ""`).
  - Update `TuiIcons::for_nerd_font(true)` to strictly 1-cell BMP PUA glyphs (`toggle_on: "\u{f205}"`, `toggle_off: "\u{f204}"`, `checked: "\u{f058}"`, `unchecked: "\u{f10c}"`, `tri_inherit: "◐"`, `pill_left: "\u{e0b6}"`, `pill_right: "\u{e0b4}"`, keeping existing tab/search/status/pointer glyphs).
  - Add `toggle_switch(bool)` helper and update `icons.rs` unit tests to assert 1-cell widths and UTF-8 / Nerd Font invariants.
- **`src/tui/style.rs` (new, re-exported in `src/tui/mod.rs`)**:
  - `rounded_block(title, border_style)` returning `Block::default().borders(Borders::ALL).border_type(BorderType::Rounded)...`
  - `soft_pill_spans(label, fg, bg, capped_if_nerd_font, icons)` and `pill_display_width(...)` so mouse hit rects always match rendered cell widths across Nerd Font ON/OFF.
  - `semantic_switch_spans(on, on_label, off_label, icons)` returning color-coded ON (green/bold) vs OFF (dark gray/dim) switch spans.
  - `semantic_check_circle_span(checked, icons)` returning color-coded `◉`/`\u{f058}` (green/bold) vs `○`/`\u{f10c}` (dark gray).
  - `semantic_tri_bool_span(value: Option<bool>)` returning `◐ Inherit`, `● On`, or `○ Off` with matching colors.
  - `section_divider_line(title, width)` (`── Title ───`) and `stepper_value(text)` (`‹ text ›`).
- **Tests (`src/tui/icons.rs`, `src/tui/style.rs`, and any existing test asserting strict ASCII `TuiIcons` defaults)**: Verify 1-cell width invariants, exact pill width parity, and color-coded switch/check-circle span generation.

## Capabilities

### New Capabilities
- `tui-rounded-design-system`: Shared UTF-8 rounded border, soft pill, and color-coded semantic split switch/check-circle primitives.

### Modified Capabilities
- `tui-decluttered-chrome-and-theme-browser`: Update `TuiIcons` non-Nerd-Font tier to the UTF-8 rounded baseline and add switch/check-circle/pill-cap glyphs.

## Impact

- **Parent Wave:** `openspec/changes/epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui/`
- **Depends on:** None (first phase of Wave 2).
- **Downstream consumers:** `epic-3-ux-and-agents-wave-2-phase-2-separated-live-preview`, `epic-3-ux-and-agents-wave-2-phase-3-rounded-screens-and-modals`, and Wave 3's Visual Color Picker modal.
