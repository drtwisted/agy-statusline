# Design

## Context

See `proposal.md` and parent wave design (`openspec/changes/epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui/design.md`). Phase 1 introduces the shared UTF-8 rounded UI primitives in `src/tui/style.rs` and upgrades `src/tui/icons.rs` so Phase 2 (Separated Live Preview), Phase 3 (Rounded Screens & Modals), and Wave 3 (Visual Color Picker) can compose consistent rounded blocks, soft pills, and color-coded semantic toggles/check-circles with exact cell-width guarantees.

## Goals / Non-Goals

**Goals:**
- Upgrade `TuiIcons` (`src/tui/icons.rs`) to the UTF-8 rounded baseline (`for_nerd_font(false)`) and rounded BMP PUA glyph set (`for_nerd_font(true)`), adding `toggle_on`, `toggle_off`, `tri_inherit`, `pill_left`, `pill_right`, and `toggle_switch(bool)`.
- Create `pub mod style` (`src/tui/style.rs`, re-exported from `src/tui/mod.rs`) with reusable builders:
  - `rounded_block(title: impl Into<String>, border_style: Style) -> Block<'static>`
  - `rounded_block_plain(border_style: Style) -> Block<'static>`
  - `soft_pill_spans(label: &str, fg: Color, bg: Color, bold: bool, capped_if_nerd: bool, icons: TuiIcons) -> Vec<Span<'static>>`
  - `soft_pill_width(label: &str, capped_if_nerd: bool, icons: TuiIcons) -> u16`
  - `action_pill_span(label: &str, fg: Color, bold: bool) -> Span<'static>` (renders `"( <label> )"`)
  - `semantic_switch_spans(on: bool, on_label: &str, off_label: &str, icons: TuiIcons) -> Vec<Span<'static>>`
  - `semantic_check_circle_span(checked: bool, icons: TuiIcons) -> Span<'static>`
  - `semantic_tri_bool_span(value: Option<bool>, icons: TuiIcons) -> Span<'static>`
  - `section_divider_line(title: &str, width: usize) -> Line<'static>`
  - `stepper_text(value: &str) -> String` (`"‹ {value} ›"`)
- Keep the entire workspace test suite green (updating any existing tests that specifically asserted old strict-ASCII `TuiIcons` glyphs like `[x]`/`[ ]`, `>`, `*`, or old square Nerd Font `\u{f046}`/`\u{f096}`).

**Non-Goals:**
- Migrating `chrome.rs`, `layout.rs`, `gallery.rs`, `inspector.rs`, `themes.rs`, `host_tab.rs`, `settings.rs`, `welcome.rs`, or `dialogs.rs` borders/layouts yet (owned by Phases 2 and 3).

## Decisions

### 1. Exact `TuiIcons` UTF-8 & Nerd Font glyph table
- `TuiIcons::for_nerd_font(true)` (strictly 1-cell BMP PUA or geometric symbols):
  - `tab_status_line: "\u{f0ae}"`, `tab_window_title: "\u{f2d0}"`, `tab_themes: "\u{f1fc}"`, `tab_host: "\u{f120}"`, `tab_settings: "\u{f013}"`
  - `search: "\u{f002}"`
  - `checked: "\u{f058}"` (`fa-check-circle`), `unchecked: "\u{f10c}"` (`fa-circle-o`)
  - `toggle_on: "\u{f205}"` (`fa-toggle-on`), `toggle_off: "\u{f204}"` (`fa-toggle-off`)
  - `tri_inherit: "\u{25d0}"` (`◐`)
  - `pill_left: "\u{e0b6}"` (``), `pill_right: "\u{e0b4}"` (``)
  - `status_ok: "\u{f00c}"`, `status_warn: "\u{f071}"`, `status_error: "\u{f00d}"`
  - `swatch_dot: "\u{25cf}"` (`●`), `pointer: "\u{f0da}"`
- `TuiIcons::for_nerd_font(false)` (standard UTF-8 rounded baseline — zero PUA codepoints):
  - `tab_*`: `""`
  - `search: "⌕"` (`U+2315`, 1-cell)
  - `checked: "◉"` (`U+25C9`, 1-cell), `unchecked: "○"` (`U+25CB`, 1-cell)
  - `toggle_on: "(─●)"` (4 cells), `toggle_off: "(○─)"` (4 cells)
  - `tri_inherit: "◐"` (`U+25D0`, 1-cell)
  - `pill_left: ""`, `pill_right: ""`
  - `status_ok: "● OK"`, `status_warn: "▲ WARN"`, `status_error: "× ERR"`
  - `swatch_dot: "●"` (`U+25CF`, 1-cell), `pointer: "▸"` (`U+25B8`, 1-cell)
- Note: Verify `display_width_plain("⌕") == 1` via `unicode-width` in unit tests! (If `unicode-width` measures `U+2315` as 1 cell, great; if not, fall back to a verified 1-cell UTF-8 symbol like `"○"` or `"?"` — unit tests enforce exact `display_width_plain` invariants!)

### 2. Color-coded semantic split helper styling (`src/tui/style.rs`)
- `semantic_switch_spans(on, on_label, off_label, icons)`:
  - When `on == true`: `[Span::styled(icons.toggle_switch(true), Color::Green + BOLD), Span::raw(" "), Span::styled(on_label, Color::Green + BOLD)]`.
  - When `on == false`: `[Span::styled(icons.toggle_switch(false), Color::DarkGray + DIM), Span::raw(" "), Span::styled(off_label, Color::DarkGray)]`.
- `semantic_check_circle_span(checked, icons)`:
  - `checked == true`: `Span::styled(icons.checkbox(true), Color::Green + BOLD)`.
  - `checked == false`: `Span::styled(icons.checkbox(false), Color::DarkGray)`.
- `semantic_tri_bool_span(value, icons)`:
  - `None`: `Span::styled(format!("{} Inherit", icons.tri_inherit), Color::Gray)`
  - `Some(true)`: `Span::styled("● On", Color::Green + BOLD)`
  - `Some(false)`: `Span::styled("○ Off", Color::DarkGray)`
- `soft_pill_spans(label, fg, bg, bold, capped_if_nerd, icons)`:
  - When `capped_if_nerd && icons.enabled`: `[Span::styled(icons.pill_left, fg=bg), Span::styled(format!(" {label} "), fg=fg, bg=bg, bold?), Span::styled(icons.pill_right, fg=bg)]`. Total width = `display_width_plain(label) + 4` (`1 + 1 + w + 1 + 1`).
  - Otherwise: `[Span::styled(format!(" {label} "), fg=fg, bg=bg, bold?)]`. Total width = `display_width_plain(label) + 2`.
  - `soft_pill_width` computes the exact same width so layout hit rects never drift from rendered pills.

## Risks / Trade-offs

- **Existing tests in `tests/tui_*.rs` and `src/tui/*.rs` checking old `[x]`/`[ ]`, `>`, `*`, or `\u{f046}`/`\u{f096}` strings** -> Task 2.1 audits and updates those exact glyph assertions to match the upgraded `TuiIcons` UTF-8 / rounded BMP PUA table while preserving all behavioral assertions.
- **`U+2315` (`⌕`) cell width across `unicode-width 0.2`** -> Unit test in `src/tui/icons.rs` directly asserts `display_width_plain(icons.search) == 1`, guaranteeing zero layout drift.
