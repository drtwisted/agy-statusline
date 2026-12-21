# Design

## Context

See `proposal.md` for motivation and scope, and `openspec/changes/epic-2-workbench-themes/design.md` for epic-level architecture.

Waves 1–3 landed the Gemini Neon/Carbon/Helium models, `QuotaWidget` isolation, stale hook binary diagnostics, `ThemeKind` (`layout`/`color`/`compound`), `ThemePalette`, `GlobalConfig.use_theme_bg: false`, universal Nerd Font detection + widget icons, and the 26-preset catalog (`6 Layout`, `16 Color`, `4 Compound`).

However, the TUI in `src/tui/` still allocates 3 header rows (`title_bar` at Row 0, 2-row `top_strip` at Rows 1–2), displays debug breakpoint suffixes like `(Wide Split (3-col))` in `[2]` titles, keeps TUI chrome strictly ASCII, exposes neither `nerd_font` nor `use_theme_bg` in Settings/Welcome, and renders `[Themes]` as a flat 26-item list with no kind filters or color swatches.

## Goals / Non-Goals

**Goals:**
- Collapse top chrome into a single `[1]` navigation row (`Row 0`) while preserving `[1]`–`[4]` numeric focus prefixes and stripping debug breakpoint suffixes from `[2]`/`[3]` borders.
- Consolidate `Mock: < Scenario >` (clickable prev/next cycle pill + `m`/`M`), `[PREVIEW: ...]`, line actions, adaptive `Title:` preview row, and status bar lines inside `[4] Live Preview` with zero overlapping hit rects down to `40x12`.
- Centralize Nerd Font TUI chrome in `src/tui/icons.rs` (`TuiIcons::for_nerd_font(bool)`) using strictly 1-cell BMP PUA codepoints with clean ASCII fallbacks, and expose `Nerd Font` (`Auto | On | Off`) and `Theme BG` (`Transparent | Solid`) in `[Settings]` and `[Welcome]`.
- Upgrade `[Themes]` with clickable `All | Layout | Color | Compound` filter tabs (`f`/`F`), inline 5-dot palette swatches, live `Theme BG` toggle (`b` or click), kind-aware apply UX, and starter Layout + Color selection in `[Welcome]`.

**Non-Goals:**
- Changing piped CLI `statusLine`/`--title` behavior or relaxing TUI crate isolation (`ratatui`/`crossterm` remain strictly inside `src/tui/`).
- Using astral-plane Nerd Font codepoints (`>= U+F0000`) in Ratatui chrome where terminal emulators disagree on cell width.

## Decisions

### Decision 1: 1-Row `[1]` Top Navigation Bar & Consolidated `[4] Live Preview` Dock (D-001)
- **Choice:**
  - Remove the separate Row-0 `title_bar` and Row-2 `top_strip_row2` from `WorkbenchLayout::compute`. Allocate Row 0 (`height = 1`) exclusively to `top_strip`: `[1] [Status Line] [Window Title] [Themes] [Host: agy] *` with right-aligned `[Settings]`. Optional `degraded_banner` shifts up from Row 3 to Row 1, reclaiming 2 vertical rows for `middle_area` (`[2]` / `[3]`).
  - Strip ` ({})` breakpoint debug labels from `[2]` border titles (`" [2] Status Line "`, `" [2] Window Title "`, `" [2] Themes "`, `" [2] Host: agy "`).
  - Consolidate preview controls into `[4] Live Preview`:
    - `bottom_header` hosts: left title (`─[4] Live Preview (1/1)` or compact `─[4]` when tight), clickable `Mock: < Working >` (`mock_prev_rect` on `<`, `mock_next_rect` on `>`, or compact `<Working>` on narrow/compact widths where left/right halves or arrows cycle cleanly without overlapping `line_action_rects`), `[PREVIEW: ...]` / interaction badge when space permits, and right-aligned `[+Line] [-Line] [Clone] [Clear]`.
    - Inside `preview_inner`, show the clickable `Title: ...` row as the first inner row (`title_preview_rect: Option<Rect>`) whenever `area.height >= 16` OR `active_tab == WorkbenchTab::WindowTitle` (provided `bottom_bar` still keeps `middle_area.height >= 3`), auto-collapsing on tight viewports (`height < 16` on non-`Window Title` tabs, including `40x12`) while preserving `app.title_bar_spans` click-to-inspect interaction whenever shown.
- **Rationale:** Reclaims 2 rows across every viewport, eliminates top bracket clutter, keeps `[1]`–`[4]` focus indicators unmistakable, and co-locates all preview state inside `[4]`.
- **Alternatives Considered:**
  - *Hide `Title:` on all non-`Window Title` tabs:* Loses live window-title visibility during normal editing on standard/wide terminals (`>= 16` rows).
  - *Keep `Title:` always visible at `40x12`:* Starves `[2]` Main Pane when a degraded banner and multi-line status bar are active.

### Decision 2: `[Themes]` 3-Kind Filter Tabs, Inline 5-Dot Swatches & Live `Theme BG` Toggle (D-002)
- **Choice:**
  - Add `ThemeFilterKind` (`All`, `Layout`, `Color`, `Compound`) to `ThemesState` (default `All`), rendered on Row 0 of `[Themes]` as clickable `[All (26)] [Layout (6)] [Color (16)] [Compound (4)]` pills (reflecting live `PresetCatalog` counts including user presets). Cycle via `f` (next) / `F` (prev) or mouse click, keeping `h`/`l`/`Left`/`Right`/`s` intact for apply-scope cycling.
  - Add a clickable `[BG: Transparent]` / `[BG: Solid]` toggle pill in `[Themes]` (hotkey `b`) that mutates `app.config.globals.use_theme_bg` via `mutate_config` (undoable) and refreshes any staged preview immediately.
  - Render inline 5-dot swatches (`● ● ● ● ●` in Nerd Font / Unicode or `#####` ASCII fallback colored via `color_spec_to_ratatui`) using `[fg, cwd/info, git/success, model/warning, quota/critical]` (plus `palette.bg` indicator on swatch background when `use_theme_bg` is active or in `[3] Theme Details`) beside every `Color` and `Compound` preset row.
  - Keep `apply_preset` kind-aware defaults: when highlighting/applying a `ThemeKind::Color` preset, show clear kind badge `[Color]` (and `[Layout]` / `[Compound]`), omit redundant `TitlePreserved` warnings, and in `[Welcome]` support independent Starter Layout (`Default`, `Minimal`, `Compact`, `Detailed`, `Powerline`) and Starter Color (`None`, `Kanagawa Wave`, `Kanagawa Dragon`, `Kanagawa Lotus`, `Catppuccin Mocha`, `Tokyo Night`, etc.) rows alongside `Nerd Font`.
- **Rationale:** Zero keybinding conflicts, preserves existing scope-cycling tests/muscle memory, makes the 26-theme catalog scannable at a glance, and lets users test transparent vs. solid theme backgrounds right inside `[Themes]`.
- **Alternatives Considered:**
  - *Rebinding `h`/`l` to kind filters:* Breaks existing muscle memory and tests that use `Left`/`Right`/`h`/`l` for apply scope.
  - *Placing `Theme BG` only in `[Settings]`:* Forces extra modal round-trips while evaluating light/dark themes.

### Decision 3: Centralized 1-Cell BMP PUA `TuiIcons` & `Settings` / `Welcome` Controls (D-003)
- **Choice:**
  - Create `src/tui/icons.rs` exporting `TuiIcons` with `pub const fn for_nerd_font(enabled: bool) -> Self`, resolved each frame from `app.resolved_nerd_font()` (evaluating `app.effective_preview_config().globals.nerd_font` against `app.render_options`, so `RenderOptions::default()` stays deterministically `false` in headless tests unless `nerd_font: NerdFontMode::On` or `nerd_font_override: Some(true)` is set).
  - Use strictly 1-cell BMP PUA codepoints when `enabled == true` (verified via unit test asserting `display_width_plain(glyph) == 1` for every single icon!):
    - Tabs: Status Line `"\u{f0ae}"`, Window Title `"\u{f2d0}"`, Themes `"\u{f1fc}"`, Host `"\u{f120}"`, Settings `"\u{f013}"`
    - Controls/Status: Search `"\u{f002}"`, Checked `"\u{f046}"`, Unchecked `"\u{f096}"`, Ok `"\u{f00c}"`, Warn `"\u{f071}"`, Error `"\u{f00d}"`, Swatch dot `"●"` (`U+25CF`, 1-cell width; ASCII fallback `"*"` or `"#"`), Pointer `"\u{f0da}"` (fallback `">"`)
  - Add `SettingsRow::GlobalNerdFont` (`Auto | On | Off`) and `SettingsRow::GlobalUseThemeBg` (`Transparent | Solid`) at the top of the `E9` Global Styling section in `src/tui/settings.rs` with immediate live preview + undo/redo, and add `Nerd Font` + starter Layout/Color rows in `src/tui/welcome.rs`.
- **Rationale:** Guarantees zero double-width Ratatui border corruption across terminals, single source of truth for ASCII vs. Nerd Font chrome, and 100% deterministic headless test suites.

### Decision 4: Atomic Three-Phase Decomposition (D-004)
- **Choice:** Split Wave 4 into three sequential, independently verifiable Tier 3 phases carrying the full parent wave prefix `epic-2-workbench-themes-wave-4`:
  1. **`epic-2-workbench-themes-wave-4-phase-1-chrome-and-preview-dock`**
     - Refactor `src/tui/layout.rs`, `src/tui/chrome.rs`, `src/tui/input.rs`, and `src/tui/app.rs` to collapse top chrome to 1-row `[1]` nav bar, strip debug breakpoint labels from `[2]`/`[3]` borders, relocate clickable `Mock: < Scenario >` (`mock_prev_rect`, `mock_next_rect`), `[PREVIEW: ...]`, and adaptive `Title:` preview row (`title_preview_rect`) into `[4] Live Preview`.
     - Update layout unit tests and `tests/tui_shell_and_layout.rs` / `tests/tui_gallery_inspector_and_interaction.rs` / `tests/tui_e2e_workbench.rs` hit-test geometry checks.
  2. **`epic-2-workbench-themes-wave-4-phase-2-nerd-font-tui-and-settings`**
     - Create `src/tui/icons.rs` (`TuiIcons::for_nerd_font(bool)`) with 1-cell width unit tests and wire Nerd Font / ASCII chrome across `chrome.rs`, `gallery.rs`, `inspector.rs`, `host_tab.rs`, `settings.rs`, `welcome.rs`, and `themes.rs`.
     - Add `GlobalNerdFont` (`Auto | On | Off`) and `GlobalUseThemeBg` (`Transparent | Solid`) rows to `src/tui/settings.rs` and `Nerd Font` control to `src/tui/welcome.rs`, with tests in `tests/tui_settings_window.rs` and `src/tui/icons.rs`.
  3. **`epic-2-workbench-themes-wave-4-phase-3-themes-browser-and-e2e`**
     - Upgrade `src/tui/themes.rs` and `src/tui/app.rs` (`ThemesState`) with `ThemeFilterKind` (`All | Layout | Color | Compound`) tabs (`f`/`F` + mouse), inline 5-dot palette swatches, live `Theme BG` toggle (`b` + mouse), rich `[3] Theme Details` palette swatches, and updated starter Layout + Color picker in `src/tui/welcome.rs`.
     - Update and expand `tests/tui_welcome_themes_host_dialogs.rs` and `tests/tui_e2e_workbench.rs` across the full responsive matrix (`160x45`, `120x35`, `80x24`, `60x20`, `40x12`, `36x10`), Nerd Font on/off chrome checks, and piped-mode TUI isolation checks.

## Risks / Trade-offs

- **[Existing tests asserting `layout.title_bar`, `layout.mock_rects`, or `"Wide Split (3-col)"` text]** → Phase 1 updates `tests/tui_shell_and_layout.rs`, `tests/tui_gallery_inspector_and_interaction.rs`, and `tests/tui_e2e_workbench.rs` cleanly in lockstep with the layout refactor so every test stays green after each phase.
- **[Compact `40x12` bottom header width crowding `[4]`, `<Working>`, and `[+Line][-Line][Clone][Clear]`]** → At narrow/compact widths (`width < 76`), compact `[4]` title + `<Working>` + right-aligned action buttons gracefully by truncating/shortening labels (`+L -L Cl X` or eliding lower-priority chrome) so `rects_overlap` is strictly `false` at every width down to `40x12` (enforced by unit tests in `src/tui/layout.rs`).
- **[Filtering `[Themes]` changes `selected_preset` indexing between filtered list and full `catalog.presets`]** → Store `selected_preset` as the index into `catalog.presets` (or map via `filtered_indices() -> Vec<usize>`) so `preset_rects` always carry canonical catalog indices and switching filters cleanly clamps to the first matching preset without panics.
