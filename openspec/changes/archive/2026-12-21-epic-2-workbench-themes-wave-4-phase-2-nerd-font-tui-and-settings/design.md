# Design

## Context

See `proposal.md` and parent wave `openspec/changes/epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux/design.md` (Decisions 3 and 4).

Wave 4 Phase 1 collapsed the top chrome to 1 row (`[1]`) and consolidated `[4] Live Preview`. Phase 2 introduces centralized 1-cell BMP PUA Nerd Font TUI chrome (`src/tui/icons.rs`) with clean ASCII fallback and exposes `Nerd Font` (`Auto | On | Off`) and `Theme BG` (`Transparent | Solid`) in `src/tui/settings.rs` plus `Nerd Font` in `src/tui/welcome.rs`.

## Goals / Non-Goals

**Goals:**
- Create `src/tui/icons.rs` (`TuiIcons::for_nerd_font(bool)`) with strictly 1-cell BMP PUA glyphs (`U+E000`–`U+F8FF`) and ASCII fallbacks, verified by unit tests.
- Add `WorkbenchApp::resolved_nerd_font(&self) -> bool` using Wave 2's `resolve_nerd_font(self.effective_preview_config().globals.nerd_font, &self.render_options)` so headless tests using `RenderOptions::default()` stay deterministically `false` unless `NerdFontMode::On` or `nerd_font_override: Some(true)` is set.
- Wire `TuiIcons` across `chrome.rs`, `layout.rs` (keeping Row 0 tab/`[Settings]` hit-rect widths aligned when icons are rendered), `gallery.rs`, `inspector.rs`, `host_tab.rs`, `settings.rs`, `welcome.rs`, and `themes.rs`.
- Add `SettingsRow::GlobalNerdFont` (`Auto | On | Off`) and `SettingsRow::GlobalUseThemeBg` (`Transparent | Solid`) to `src/tui/settings.rs`, and a `Nerd Font` cycle row to `src/tui/welcome.rs`.

**Non-Goals:**
- `[Themes]` 3-kind filter tabs (`All | Layout | Color | Compound`), inline 5-dot color swatches, live `[BG: ...]` pill in `[Themes]`, or Welcome independent Starter Color selector (all deferred to Phase 3).

## Decisions

### Decision 1: `TuiIcons` Struct & Strict 1-Cell BMP PUA Table
- **Choice:** Define `pub struct TuiIcons` in `src/tui/icons.rs` with `pub const fn for_nerd_font(enabled: bool) -> Self`:
  - `tab_status_line`: `"\u{f0ae}"` (off: `""`)
  - `tab_window_title`: `"\u{f2d0}"` (off: `""`)
  - `tab_themes`: `"\u{f1fc}"` (off: `""`)
  - `tab_host`: `"\u{f120}"` (off: `""`)
  - `tab_settings`: `"\u{f013}"` (off: `""`)
  - `search`: `"\u{f002}"` (off: `"/"`)
  - `checked`: `"\u{f046}"` (off: `"[x]"`)
  - `unchecked`: `"\u{f096}"` (off: `"[ ]"`)
  - `status_ok`: `"\u{f00c}"` (off: `"OK"`)
  - `status_warn`: `"\u{f071}"` (off: `"WARN"`)
  - `status_error`: `"\u{f00d}"` (off: `"ERR"`)
  - `swatch_dot`: `"\u{25cf}"` (`●`, 1-cell; off: `"*"`)
  - `pointer`: `"\u{f0da}"` (off: `">"`)
  - Helper `tab_prefix(tab: WorkbenchTab) -> &'static str` returning `"<glyph> "` when enabled and `""` when disabled so `layout.rs` and `chrome.rs` share exact label widths!
- **Rationale:** Guarantees zero width mismatch between rendered top-bar tabs/`[Settings]` and their mouse hit rects in both ASCII and Nerd Font modes, while keeping ASCII mode byte-for-byte compatible with existing tests.

### Decision 2: Top-Bar Hit Rect Alignment with Optional Tab Icons
- **Choice:** Add `compute_with_options` (or pass `nerd_font: bool` into `compute_row1_hit_rects` via `WorkbenchLayout::compute_for_frame(area, is_degraded, inspector_overlay_open, status_line_count, show_title_preview, nerd_font)` while keeping `WorkbenchLayout::compute` and `compute_with_title` defaulting `nerd_font = false` for backward compatibility). When `nerd_font == true`, each tab pill renders `[{icon} {label}]` (`+2` cols) and `[Settings]` renders `[{icon} Settings]` (`+2` cols) when horizontal space allows (falling back to plain `[label]` if `row.width < 76` so narrow/compact widths never clip tabs or `[Settings]`).
- **Rationale:** Preserves exact mouse click hit testing on every tab and `[Settings]` at all widths whether Nerd Font is on or off.

### Decision 3: `SettingsRow::GlobalNerdFont`, `GlobalUseThemeBg`, and Welcome `Nerd Font` Row
- **Choice:**
  - In `src/tui/settings.rs`: add `SettingsRow::GlobalNerdFont` (`Auto | On | Off`, cycled via `Enter`/`Space`/`Left`/`Right`/`h`/`l`/`+`/`-` or click) and `SettingsRow::GlobalUseThemeBg` (`Transparent | Solid`, toggled via `Enter`/`Space`/`Left`/`Right`/`h`/`l` or click) at the top of the `Global Status Line Styling (E9)` section, mutating `config.globals.nerd_font` / `config.globals.use_theme_bg` via undoable `app.mutate_config(...)`.
  - In `src/tui/welcome.rs`: add `WelcomeRow::NerdFont` right below `WelcomeRow::StarterPreset` cycling `app.config.globals.nerd_font` (`Auto | On | Off`) with live preview update behind Welcome (keeping `StarterPreset` row behavior intact so Phase 3 can add independent Starter Color cleanly without churning twice).
- **Rationale:** Surfaces both Wave 2 global controls directly in Settings and makes Nerd Font discoverable during first-run onboarding.

## Risks / Trade-offs

- **[Adding `WelcomeRow::NerdFont` shifts subsequent row indices in Welcome]** → Existing tests (`tests/tui_welcome_themes_host_dialogs.rs`, `tests/tui_e2e_workbench.rs`) already look up rows by `WelcomeRow` enum variant (`iter().position(|r| matches!(r, ...))`); audit and verify all Welcome tests pass cleanly.
- **[Checkbox rendering `[x]` / `[ ]` assertions in `tests/tui_settings_window.rs` or `tests/tui_welcome_themes_host_dialogs.rs`]** → Because `RenderOptions::default()` resolves `nerd_font` to `false`, all existing headless tests continue seeing `[x]` / `[ ]` ASCII checkboxes, while new targeted tests explicitly enable `NerdFontMode::On` to assert BMP PUA icon rendering!
