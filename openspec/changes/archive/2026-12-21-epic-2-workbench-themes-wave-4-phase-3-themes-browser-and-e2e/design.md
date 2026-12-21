# Design

## Context

See `proposal.md` and parent wave `openspec/changes/epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux/design.md` (Decisions 2 and 4).

Wave 4 Phase 1 delivered the 1-row `[1]` nav bar and consolidated `[4] Live Preview` dock; Phase 2 delivered centralized 1-cell BMP PUA `TuiIcons` and `Nerd Font` / `Theme BG` controls in Settings and Welcome. Phase 3 completes Wave 4 and Epic 2 by upgrading `[Themes]` into a 3-kind browser with inline 5-dot color swatches and a live `Theme BG` toggle, adding independent starter Color selection in Welcome, and verifying the complete responsive/E2E matrix (`160x45`..`36x10`).

## Goals / Non-Goals

**Goals:**
- Add `ThemeFilterKind` (`All`, `Layout`, `Color`, `Compound`) to `ThemesState` with clickable filter pills (`[All (N)] [Layout (N)] [Color (N)] [Compound (N)]`) and `f` / `F` keyboard cycling (keeping `h`/`l`/`Left`/`Right`/`s` for apply scope).
- Add a live `[BG: Transparent]` / `[BG: Solid]` toggle pill in `[Themes]` (hotkey `b` + mouse click) mutating `app.config.globals.use_theme_bg` via undoable `mutate_config` and refreshing staged theme preview immediately.
- Render inline 5-dot color swatches using `TuiIcons::swatch_dot` colored via `color_spec_to_ratatui` on every `Color` and `Compound` preset row (plus `[Layout]` / `[Color]` / `[Compound]` kind tags and expanded palette swatches in `[3] Theme Details`).
- Add independent `WelcomeRow::StarterColor` (`selected_color_idx`, cycling `None` + built-in `Color` themes) in `src/tui/welcome.rs`, composing cleanly with `WelcomeRow::StarterPreset` (keeping `Layout` indices `1=Default`, `2=Minimal`, `3=Compact`, `4=Detailed` preserved).
- Expand `tests/tui_welcome_themes_host_dialogs.rs` and `tests/tui_e2e_workbench.rs` to cover kind filtering, 5-dot swatches, live `Theme BG` toggle, Welcome Layout+Color composition, Nerd Font on/off chrome, and `40x12` in the full responsive viewport matrix.

**Non-Goals:**
- Changing core `PresetCatalog` or `ThemePalette` schemas (already complete in Waves 2–3).

## Decisions

### Decision 1: Canonical Catalog Indexing Under Filtered `[Themes]` List
- **Choice:** Add `ThemeFilterKind` (`All`, `Layout`, `Color`, `Compound`, defaulting to `All`) and `filter_rects: Vec<(ThemeFilterKind, Rect)>` + `bg_toggle_rect: Rect` to `ThemesState` in `src/tui/app.rs`. Keep `selected_preset: usize` as the canonical index into `catalog.presets`, and add helper `filtered_preset_indices(app: &WorkbenchApp) -> Vec<usize>` returning matching indices in catalog order.
  - Navigation (`j`/`k`/`Up`/`Down`/`g`/`G`/scroll) moves within `filtered_preset_indices`, updating `selected_preset` to the canonical catalog index and keeping `scroll_offset` relative to the filtered slice.
  - Switching `filter_kind` (via `f`/`F` or clicking a filter pill) preserves `selected_preset` if still in the filtered set, otherwise selects the first matching preset and stages its live preview.
- **Rationale:** Keeps `preset_rects` carrying canonical catalog indices, avoids out-of-bounds bugs across filter switches, and preserves compatibility with existing hover/click tests (`All` is default).

### Decision 2: Inline 5-Dot Swatches & `[3] Theme Details` Palette Swatch Display
- **Choice:** For any preset carrying `visual_globals.palette: Some(palette)`, extract 5 representative swatch colors `[fg, cwd/info, git_status/success, model/warning, quota/critical]` mapped through `color_spec_to_ratatui(color, app.resolved_color_level())`. Render `● ● ● ● ●` (or `* * * * *` when ASCII fallback is active, using `icons.swatch_dot` spaced or compact `●●●●●` when width is tight) beside the preset label, using `palette.bg` as swatch span background when `use_theme_bg` is enabled so users can visually compare transparent vs. solid swatches. In `[3] Theme Details`, render `Kind: Layout | Color | Compound`, tags, description, and labeled color swatches (`FG`, `BG`, `Info`, `Ok`, `Warn`, `Crit`).
- **Rationale:** Gives immediate, authentic color preview right inside the theme list without needing extra rows per preset, keeping 1-row-per-preset density high even on narrow viewports.

### Decision 3: `[Themes]` Row Budget & Live `Theme BG` Toggle
- **Choice:**
  - Row 0: Kind filter tabs (`[All (26)] [Layout (6)] [Color (16)] [Compound (4)]`), compacting counts on narrow widths if needed so pills never overlap.
  - Row 1: Apply scope pills (`Lines Only`, `Lines + Title`, `Visual Only`, `Full`).
  - Row 2: Action buttons (`[Apply] [Revert] [Reload]`) + right-side/inline `[BG: Transparent]` / `[BG: Solid]` toggle pill (`bg_toggle_rect`).
  - `b` key in `handle_themes_key` (or clicking `bg_toggle_rect`) toggles `app.config.globals.use_theme_bg` via `app.mutate_config(...)`, updates `status_message`, and re-stages the current theme preview if staged so `[4] Live Preview` updates immediately.
- **Rationale:** Every control fits cleanly within 3 header rows (reclaimed by Phase 1's 1-row top header!), leaving plenty of vertical space for the preset list and diagnostic banner.

### Decision 4: Independent Starter Layout & Starter Color in `[Welcome]`
- **Choice:** Keep `WelcomeRow::StarterPreset` cycling `0 = Keep Current` + `builtin_presets()` filtered to `Layout` (preserving indices `1=Default`, `2=Minimal`, `3=Compact`, `4=Detailed`, `5=Powerline`, `6=Nerd Font`) and add `WelcomeRow::StarterColor` right beneath it cycling `0 = Keep Current` + `builtin_color_presets()` (`Kanagawa Wave`, `Kanagawa Dragon`, `Kanagawa Lotus`, `Catppuccin Mocha`, etc.). A shared `stage_welcome_preview(app)` composes the selected Layout (if `> 0`) followed by the selected Color (if `> 0`) onto `app.config` (preserving `_local`) so `[4] Live Preview` behind Welcome previews both live and dismissal applies them atomically as one undoable edit!
- **Rationale:** Preserves backward compatibility with existing Welcome tests that pick `"Compact"` at index `3` while letting first-time users immediately pair any Layout with Kanagawa or any other built-in Color palette.

## Risks / Trade-offs

- **[Adding Row 0 filter tabs in `[Themes]` uses 1 extra header row in `[2]`]** → Phase 1 reclaimed 2 vertical rows from the top header, so `[Themes]` still has net `+1` more list row than before Epic 2!
- **[Existing `tests/tui_welcome_themes_host_dialogs.rs` / `tests/tui_e2e_workbench.rs` Welcome row count]** → Audit `WelcomeRow` lookups and ensure all Welcome/Themes/E2E tests pass cleanly across all 6 viewports (`160x45`, `120x35`, `80x24`, `60x20`, `40x12`, `36x10`).
