# Design

## Context

Phase 1 of Wave 2 (`epic-5-themes-and-caps-wave-2-pickers-and-preview-ux`) builds the standalone, reusable Option A rounded Symbol Picker modal (`src/tui/symbol_picker.rs`) and wires its state, live preview overlay, rendering, and input dispatch into `WorkbenchApp`, `chrome.rs`, `input.rs`, and `mod.rs`. Phase 2 will wire individual Property Inspector and Settings rows to call `app.open_symbol_picker(...)`.

## Goals / Non-Goals

**Goals:**
- Mirror `src/tui/color_picker.rs` architectural patterns (state machine + `LayoutRects` + `compute_picker_modal_rect` sizing + `effective_preview_config` live staging + single undoable commit on `HistoryStack`).
- Strictly adhere to Option A (`openspec/specs/tui-rounded-design-system/spec.md`, `src/tui/style.rs`, `src/tui/icons.rs`): `rounded_block`, `soft_pill_spans_on_bg` / `soft_pill_width`, `action_button_slot_spans` with `fixed_slot = true` for modal footer buttons, `action_pill_span` for top-right close pill, and zero square-bracket chrome.
- Guarantee zero BMP PUA (`U+E000..=U+F8FF`) codepoints across tabs, catalog items, and chrome whenever `app.resolved_nerd_font() == false`.
- Use uniform `display_width_plain`-aware grid cells (`cell_w >= 4`, e.g., `4` cols in compact or `5` cols in standard width) so 1-cell symbols and 2-cell emojis share exact column alignment and clickable hit rects without border drift.

**Non-Goals:**
- Rewiring existing Inspector or Settings row activations to open the Symbol Picker (Phase 2).
- Changing `src/tui/style.rs` or `src/tui/icons.rs` public exports (existing primitives cover everything needed).
- Adding external crates.

## Architecture & Types (`src/tui/symbol_picker.rs`)

### 1. Targets & Value Semantics
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CapSide {
    Start,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SymbolPickerTarget {
    /// Widget option key in `WidgetInstance.options` (e.g., `"icon"`, `"symbol"`, `"text"`).
    InspectorOptionGlyph {
        key: String,
        label: String,
        allows_default: bool,
    },
    /// Per-widget `start_cap` or `end_cap` (`None` = inherit global, `Some("")` = suppress).
    InspectorWidgetCap {
        side: CapSide,
        title: String,
    },
    /// Per-widget `separator` (`None` = inherit global, `Some("")` = suppress).
    InspectorWidgetSeparator {
        title: String,
    },
    /// Global `config.globals.start_cap` or `config.globals.end_cap` (`None` = unset).
    GlobalCap {
        side: CapSide,
        title: String,
    },
    /// Global `config.globals.default_separator` (`None` = none/off).
    GlobalDefaultSeparator {
        title: String,
    },
}
```

Staged value representation (`staged_value: Option<String>`):
- `InspectorOptionGlyph`:
  - `None` = Default (removes `key` from `inst.options`).
  - `Some("")` = None/suppressed (inserts `Value::String("")`).
  - `Some(s)` = explicit glyph string.
- `InspectorWidgetCap` / `InspectorWidgetSeparator`:
  - `None` = Default/Inherit (`inst.start_cap` / `end_cap` / `separator = None`).
  - `Some("")` = None/Suppress (`Some(String::new())`).
  - `Some(s)` = explicit string.
- `GlobalCap`:
  - `None` = Default / None (no global cap; `cfg.globals.start_cap` / `end_cap = None`). Empty custom input normalizes to `None`.
  - `Some(s)` = explicit non-empty cap string.
- `GlobalDefaultSeparator`:
  - `( Default )` stages `Config::default().globals.default_separator` (`Some(" | ".to_owned())`).
  - `( None )` stages `None` (no separator).
  - `Some(s)` = explicit separator string (empty custom input normalizes to `None`).

### 2. Tabs & Curated Symbol Catalog
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SymbolPickerTab {
    #[default]
    Caps,
    NerdFont,
    Emoji,
    Symbols,
}
```
- `SymbolPickerTab::visible_tabs(nerd_font: bool) -> &'static [SymbolPickerTab]`:
  - `true`: `&[Caps, NerdFont, Emoji, Symbols]`
  - `false`: `&[Caps, Emoji, Symbols]`
- `initial_tab_for_target(target: &SymbolPickerTarget, nerd_font: bool) -> SymbolPickerTab`:
  - `InspectorWidgetCap` | `InspectorWidgetSeparator` | `GlobalCap` | `GlobalDefaultSeparator` => `Caps`
  - `InspectorOptionGlyph` => `if nerd_font { NerdFont } else { Emoji }`
- Each catalog item is a static `SymbolEntry { glyph: &'static str, name: &'static str, keywords: &'static str, requires_nerd_font: bool }`:
  - **`Caps`**:
    - PUA entries (`requires_nerd_font: true`): `\u{e0b6}` (rounded left pill), `\u{e0b4}` (rounded right pill), `\u{e0b0}` (powerline right), `\u{e0b2}` (powerline left), `\u{e0b1}` (powerline thin right), `\u{e0b3}` (powerline thin left), `\u{e0b8}` (lower-left slant), `\u{e0ba}` (lower-right slant), `\u{e0bc}` (upper-left slant), `\u{e0be}` (upper-right slant), `\u{e0c6}` (pixelated right), `\u{e0c7}` (pixelated left), `\u{e0ce}` (lego), `\u{e0d2}` (trapezoid left), `\u{e0d4}` (trapezoid right).
    - Non-PUA entries (`requires_nerd_font: false`): `(`, `)`, `[`, `]`, `{`, `}`, `‹`, `›`, `«`, `»`, `▌`, `▐`, `│`, `·`, `•`, `/`, `\`, `|`, `:`, `::`, ` | `, ` · `, ` / `, ` › `.
  - **`NerdFont`** (all `requires_nerd_font: true`, 1-cell BMP PUA glyphs across dev/git/ai/system/status): e.g., `\u{f121}` code, `\u{e725}` git branch, `\u{f07c}` folder, `\u{f017}` clock, `\u{f135}` rocket, `\u{f0e7}` bolt, `\u{f013}` gear, `\u{f058}` check, `\u{f057}` times, `\u{f071}` warn, `\u{f120}` terminal, `\u{f2db}` cpu/chip, `\u{f0a0}` disk/mem, `\u{f155}` dollar/cost, `\u{f0eb}` lightbulb, `\u{f023}` lock, `\u{f0ac}` globe, `\u{f080}` chart, `\u{f005}` star, `\u{f188}` bug, `\u{f09b}` github, `\u{e7a8}` rust, `\u{e73c}` python, `\u{e718}` node, `\u{f0c1}` link, `\u{f085}` gears, `\u{f201}` line chart, `\u{f0e8}` sitemap/agents, `\u{f02e}` bookmark, `\u{f06d}` fire, `\u{f132}` shield, `\u{f0f3}` bell.
  - **`Emoji`** (`requires_nerd_font: false`): `🚀`, `🤖`, `⚡`, `📁`, `🌿`, `🔥`, `⏱`, `🧠`, `💰`, `🛡`, `⚠`, `✅`, `❌`, `🎯`, `📌`, `🔒`, `🌐`, `💻`, `📊`, `✨`, `🔧`, `📦`, `🧪`, `🐛`, `🔍`, `🏷`, `💬`, `🔔`, `⭐`, `🎨`, `🧩`, `📡`.
  - **`Symbols`** (`requires_nerd_font: false`): `●`, `◉`, `○`, `◆`, `◇`, `▸`, `▹`, `▾`, `★`, `☆`, `✦`, `✧`, `⚡`, `✓`, `✗`, `±`, `∞`, `λ`, `❯`, `➜`, `→`, `←`, `↔`, `·`, `•`, `|`, `/`, `::`, `~`, `#`, `@`, `*`.

### 3. Input Modes, Focus & Navigation
- `SymbolPickerInputMode`: `Browse`, `Search` (`/`), `Custom` (`c`).
- `SymbolPickerFooterFocus`: `None` (grid focused), or focused action button (`Default`, `None`, `Apply`, `Cancel`) navigable via `Tab`/`Shift+Tab` or horizontal modal focus, while direct hotkeys remain snappy:
  - In `Browse`:
    - `Esc`: `app.cancel_symbol_picker()`
    - `Enter`: if a footer button is focused, activate it; else `app.apply_symbol_picker()`
    - `/`: enter `Search` mode
    - `c`: enter `Custom` mode (pre-filled with current staged string if `Some`)
    - `1`–`4`: switch to visible tab index `0..visible.len()`
    - `Tab` / `BackTab`: cycle visible tabs
    - `Left`/`Right`/`Up`/`Down` or `h`/`j`/`k`/`l`: move 2D grid cursor, updating `staged_value` and calling `app.refresh_symbol_picker_preview()`
    - `d`: activate `Default` quick action (stages default and refreshes preview)
    - `x` / `Delete` / `Backspace`: activate `None` quick action (stages suppress/unset and refreshes preview)
  - In `Search`:
    - `Char(ch)`: push char to `search_query`, re-filter entries (across active tab or all visible tabs when query non-empty so users find any symbol effortlessly!), clamp cursor, refresh preview if match exists.
    - `Backspace`: pop char, re-filter.
    - `Enter` / `Down`: return to `Browse` keeping filtered results active.
    - `Esc`: clear `search_query` and return to `Browse`.
  - In `Custom`:
    - `Char(ch)`: push char (stripping control characters `< 0x20` / `\x7f`), update `staged_value`, refresh preview live.
    - `Backspace`: pop char, update `staged_value`, refresh preview live.
    - `Enter`: commit custom buffer to `staged_value`, return to `Browse` (or apply if already matching).
    - `Esc`: cancel custom entry, restore pre-custom staged value, return to `Browse`.
- Mouse handling:
  - Click outside `window_rect` or on `close_button_rect` -> `cancel_symbol_picker()`.
  - Click tab pill -> switch tab (if search empty, select tab's current cursor cell; if Nerd Font Off, `NerdFont` tab is absent).
  - Click grid cell -> focus cell, stage its glyph, refresh preview; double-click or click `( Apply )` -> commit.
  - Click `search_bar_rect` -> enter `Search` mode; click `custom_input_rect` -> enter `Custom` mode.
  - Click `default_rect` / `none_rect` -> stage Default / None & refresh preview.
  - Click `apply_rect` -> `apply_symbol_picker()`; click `cancel_rect` -> `cancel_symbol_picker()`.
  - `ScrollUp` / `ScrollDown` -> move grid cursor up/down one row and refresh preview.

### 4. Rendering & Layout (`render_symbol_picker_modal`)
- Modal sizing: reuse `compute_picker_modal_rect(frame_area, middle_area)` from `color_picker.rs` (or identical bounded sizing keeping `[4] Live Preview` uncovered when `frame_area.height >= 20` and expanding cleanly down to `40x12`).
- Inner rows:
  - Row `0`: Tab strip with `soft_pill_spans` (active tab `Cyan` bg / `Black` bold fg, `capped_if_nerd = true`; inactive tabs plain `Gray`), plus right-aligned compact hint (`/ Search · c Custom` when width permits).
  - Row `1`: Search + Custom bar (shows `/ <query>` and `Custom: <buf>` with clickable `search_bar_rect` and `custom_input_rect`, compacting gracefully on narrow widths).
  - Rows `2..footer_y`: 2D uniform symbol grid!
    - Cell pitch: `cell_w = if body.width >= 44 { 5 } else { 4 }`; `cols = (body.width / cell_w).max(1)`.
    - Each cell renders centered/padded using `display_width_plain(entry.glyph)` so a 2-cell emoji (`🚀`, width 2) and a 1-cell symbol (`●`, width 1) occupy the exact same `cell_w` columns (`soft_pill_spans_on_bg` or solid highlight cell when selected, respecting `cap_bg` and zero PUA when `!icons.enabled`).
    - Scroll window tracks `grid_cursor / cols` smoothly.
  - Footer (bottom 2 rows):
    - Footer Row `0`: Live staged preview readout (e.g., `Staged: <glyph> <name>` or `Staged: (Default)` / `Staged: (None)` + active symbol description).
    - Footer Row `1`: Action buttons using `action_button_slot_spans(..., fixed_slot: true, ...)` for `( Default )`, `( None )`, `( Apply )`, `( Cancel )` (compacting labels to `Def`, `None`, `Apply`, `Esc` on narrow widths `area.width < 46` while keeping `fixed_slot = true` and exact hit rects!).

### 5. Workbench Integration
- `src/tui/app.rs`:
  - Add `pub symbol_picker: SymbolPickerState` field on `WorkbenchApp`.
  - Add `open_symbol_picker(&mut self, target: SymbolPickerTarget, current: Option<String>)`, `refresh_symbol_picker_preview(&mut self)`, `apply_symbol_picker(&mut self) -> bool`, `cancel_symbol_picker(&mut self)`.
  - Update `effective_preview_config_ref` to check `symbol_picker.open` (with `staged_preview`) alongside `color_picker`, `welcome`, and `themes`.
  - Ensure `is_text_input_active()` accounts for `symbol_picker.open && symbol_picker.is_text_mode()`.
- `src/tui/chrome.rs`:
  - Render `render_symbol_picker_modal(frame, app, layout.area, layout.middle_area)` when `app.symbol_picker.open` (same z-layer as `color_picker`, beneath `dialogs`).
- `src/tui/input.rs`:
  - Intercept key and mouse events when `app.symbol_picker.open` right alongside `app.color_picker.open` (after `dialogs.is_open()`).
- `src/tui/mod.rs`:
  - Export `pub mod symbol_picker;` and re-export key public types (`CapSide`, `SymbolEntry`, `SymbolPickerInputMode`, `SymbolPickerLayoutRects`, `SymbolPickerState`, `SymbolPickerTab`, `SymbolPickerTarget`, `render_symbol_picker_modal`).

## Risks / Trade-offs

- **Wide emoji width mismatches in terminals/Ratatui buffers**: Using `display_width_plain` for every glyph and clamping any glyph whose width exceeds `cell_w - 2` ensures every cell stays strictly inside its `Rect` with zero cell spillover or border overwrite.
- **Nerd Font Off dynamic change while picker is open**: `visible_tabs(nerd_font)` and catalog filtering both evaluate against `app.resolved_nerd_font()`, and if `active_tab == SymbolPickerTab::NerdFont` when `!nerd_font`, the picker normalizes to `Emoji` before rendering or navigating.
