# Design

## Context

See `proposal.md` and parent wave `openspec/changes/wave-8-interactive-workbench-tui/design.md` (`D-001`–`D-006`) for motivation and Wave 8 contracts.

Phase 1 (`wave-8-phase-1-tui-shell-state-and-layout`) delivered:
- `src/tui/app.rs`: `WorkbenchApp`, `WorkbenchTab`, `WorkbenchSection`, `LineAction`, `WorkbenchPrefs` (`_local.workbench`), bounded depth-100 `HistoryStack`, dirty tracking, and `RenderEngine` live preview refresh.
- `src/tui/render_bridge.rs`: 1:1 `StyledRun`/`ColorSpec` -> Ratatui `Span`/`Line` bridge.
- `src/tui/layout.rs`: Responsive `LayoutMode` (`WideSplit`, `MediumSplit`, `NarrowOverlay`, `CompactOverlay`, `TooSmall`) and `WorkbenchLayout` hit-target rects.
- `src/tui/chrome.rs`: Live Top Window Title bar, Top Mode/Mock State strip, `F8` degraded banner, middle workspace placeholders, Bottom Live Status Line preview with line actions, and Footer bar.
- `src/tui/mod.rs`: Panic-safe `TerminalGuard`, `render_workbench_frame`, and headless `run_headless_events`.

Currently the middle panes (`[2]` Gallery/Main and `[3]` Property Inspector) render Phase 1 placeholder summaries, and `src/tui/mod.rs` handles only basic shell shortcuts and chrome clicks.

## Goals / Non-Goals

**Goals:**
- Replace the `[Status Line]` and `[Window Title]` middle placeholders with a live multi-column Widget Gallery (`src/tui/gallery.rs`) and schema-driven Property Inspector (`src/tui/inspector.rs`).
- Extract event routing into `src/tui/input.rs` and the click-activate / hover-place-or-swap + opt-in drag-and-drop state machine into `src/tui/interaction.rs`.
- Achieve complete keyboard parity (`h`/`j`/`k`/`l`, `g`/`G`, arrows, `1`–`4`, `[`/`]`, `Shift+Left`/`Shift+Right`, `/`, `Enter`, `Esc`, `Delete`) with airtight text-input hotkey suppression.
- Preserve strict `ratatui`/`crossterm` isolation inside `src/tui/` and `#![deny(unsafe_code)]`.

**Non-Goals:**
- Implementing the dedicated Settings window UI (Phase 3), Welcome startup popup, `[Themes]` tab body, `[Host: agy]` tab body, or Import/Export/`F8`/Quit modals (Phase 4). Those tabs continue showing clean status placeholders until Phases 3–4.
- Executing v2 `custom_command` widgets or rendering v2 Gradient (`E4`)/Powerline (`E8`) visual effects beyond read-only Inspector extension slots.

## Decisions

### 1. Multi-Column Live Widget Gallery (`src/tui/gallery.rs`)
- **Choice:**
  - `GalleryState` embedded in `WorkbenchApp`: `search_query: String`, `category_filter: Option<WidgetCategory>`, `selected_index: usize`, `scroll_row: usize`, plus frame-updated hit rects (`search_bar_rect: Rect`, `category_rects: Vec<(Option<WidgetCategory>, Rect)>`, `tile_rects: Vec<(String, Rect)>`).
  - Filtering helper `filtered_descriptors(registry, query, category)`:
    - Filters by `category` first (when `Some(cat)`).
    - Matches `query` (trimmed, case-insensitive) via substring match across `id`, `display_name`, `description`, and `keywords`, OR ordered subsequence (fuzzy) match against `id`/`display_name` so both exact substring (`/git`) and fuzzy (`/ctxw`) queries work seamlessly.
  - Live tile preview: for each visible tile in the current viewport rows, construct a default `WidgetInstance::new(desc.id)` and render a 1-widget `Config` line through `RenderEngine::render_status_line` against `mock_scenario.build_context()` at the tile's inner width, bridging its `StyledRun`s via `render_bridge::rendered_line_to_ratatui_line`. If the widget hides under the current mock scenario, display a muted `(hidden in <scenario>)` label.
  - Each tile renders a 3-row or 4-row card (bordered or framed cell) showing `<N>. <Display Name>` on the header row and the live bridged `Line` directly underneath, highlighting active/selected/hovered states clearly.
  - Grid layout strictly uses `layout.gallery_columns` (`3` for `WideSplit`, `2` for `MediumSplit`/`NarrowOverlay`, `1` for `CompactOverlay`), ensuring `selected_index` stays clamped and auto-scrolls `scroll_row` into view on `h`/`j`/`k`/`l`/`g`/`G`/arrow navigation.
- **Alternatives Considered:** Rendering unstyled plain text in gallery tiles (loses live color fidelity); duplicating widget render logic outside `RenderEngine` (drifts from Wave 6 style cascade).

### 2. Schema-Driven Property Inspector & Window Title Editor (`src/tui/inspector.rs`)
- **Choice:**
  - `InspectorTarget`:
    - `GalleryWidget { widget_type: String }` (staging draft `WidgetInstance` for preview + `+ Add to Line N` / `+ Add to Title`)
    - `StatusLineWidget { line_index: usize, widget_index: usize }` (direct live editing of `config.lines[line_index].widgets[widget_index]`, with `Remove` and `Apply` feedback)
    - `TitleWidget { widget_index: usize }` (direct live editing of `config.title.widgets[widget_index]`, with `Remove`)
    - `TitleSettings` (edits `config.title.separator` and `config.title.max_length`)
  - Dynamic row builder `build_inspector_rows(target, config, registry)` produces a flat scrollable list of `InspectorRow` items so both keyboard (`j`/`k`/arrows/`Enter`/`Space`/`h`/`l`) and mouse click hit-testing (`row_rects: Vec<(usize, Rect)>`) operate uniformly:
    1. Live dedicated single-widget preview banner (rendered through `RenderEngine` against active `MockScenario`).
    2. Primary action buttons row (`+ Add to Line N` or `+ Add to Title` when inspecting a Gallery tile; `Apply` and `Remove` when inspecting an existing bar/title widget).
    3. Dynamic widget-specific options generated from `WidgetDescriptor.options`:
       - `OptionKind::Bool` -> checkbox toggle (`[x]`/`[ ]`)
       - `OptionKind::Enum { variants }` -> cycle / step variants (`< value >`)
       - `OptionKind::MultiSelect { variants }` -> individual toggle rows per variant
       - `OptionKind::Int { min, max, step }` -> increment/decrement (`-` / `+`, `h`/`l`) or direct numeric text edit
       - `OptionKind::Text { placeholder, max_len }` -> inline text capture field (`Enter` to edit/commit, `Esc` to cancel)
       - `OptionKind::Glyph { presets }` -> cycle preset glyphs or enter custom text
       - `OptionKind::Color` -> interactive color picker control (Basic 16 cycle, ANSI 256 index step, `#RRGGBB` truecolor hex input, Clear/`None`)
    4. Common styling controls (`fg`, `bg`, `bold`, `dim`, `raw`, `merge`, `padding`, `number_format` mode/decimals).
    5. Conditional `E7` `hide_when` checklist rows for every condition in `descriptor.supported_hide_conditions`.
    6. Window Title settings section (when on `[Window Title]` tab): `title.separator` text field and `title.max_length` numeric field.
    7. Read-only v2 extension slots (`Gradient (E4): [v2 slot - read-only]`, `Powerline (E8): [v2 slot - read-only]`, `Custom Command (D4): [v2 slot - read-only]`).
  - `ColorPickerMode` / helper: supports cycling `BasicColor` (16 colors), adjusting `Ansi256(u8)`, or entering `#RRGGBB` truecolor hex via the unified text-capture buffer (with validation feedback on invalid hex).
  - All mutations on existing widgets or `title` settings go through `WorkbenchApp::mutate_config(...)` so every edit updates live previews immediately and pushes an undo snapshot.
- **Alternatives Considered:** Hard-coding per-widget forms for all 33 widgets (unmaintainable and violates Wave 5's `OptionDescriptor` contract).

### 3. Click-Activate / Hover-Place-or-Swap State Machine & Opt-In Drag-and-Drop (`src/tui/interaction.rs`)
- **Choice:**
  - `ActiveItem`:
    - `GalleryWidget { widget_type: String }`
    - `BarWidget { line_index: usize, widget_index: usize }`
    - `TitleWidget { widget_index: usize }`
  - `HoverTarget`:
    - `None`
    - `BarWidget { line_index: usize, widget_index: usize }`
    - `BarSlot { line_index: usize, insert_index: usize }`
    - `TitleWidget { widget_index: usize }`
    - `TitleSlot { insert_index: usize }`
    - `GalleryTile { widget_type: String }`
    - `Inspector`
    - `Chrome`
  - Hit-testing on Bottom Status Line preview:
    - Uses Wave 6 `RenderedLine::hit_test(rel_col)` (from `app.last_rendered_status.lines[line_idx]`) mapped from `layout.preview_line_rects[line_idx]` to identify exact `BarWidget { line_index, widget_index }`.
    - When `rel_col` falls outside any widget span (separator gap, trailing empty space, or empty line), computes the exact `BarSlot { line_index, insert_index }` by counting how many `WidgetHitSpan`s end at or before `rel_col` (so hovering left of first widget inserts at `0`, between A and B inserts after A, past last widget appends at `widgets.len()`).
  - Hit-testing on Top Window Title preview (and clickable Title strip inside `[Window Title]` tab):
    - Computes deterministic `[start_col, end_col)` spans for each widget in `config.title.widgets` so clicking/hovering title widgets and empty title slots supports the exact same click-activate / hover-place-or-swap workflow.
  - Visual indicators:
    - Active element renders with bold accent highlight (`[ACTIVE]` badge in status/chrome + highlighted widget cell).
    - While `active.is_some()` and `prefs.hover_feedback` is `true`, hovering another widget renders a clear `[SWAP]` indicator and hovering an empty slot renders a `[PLACE]` / `[+]` indicator.
  - Clicking inside `inspector_pane` while `active.is_some()` dispatches strictly to the Inspector without executing a swap/placement.
  - Opt-in drag-and-drop:
    - `MouseEventKind::Down(Left)` on a draggable bar/title widget or gallery tile records `drag_candidate` alongside normal click-activate.
    - `MouseEventKind::Drag(Left)`: if `app.prefs().drag_and_drop` is `true`, marks `dragging = true` and updates `hover` target live. If `false`, ignores `Drag`.
    - `MouseEventKind::Up(Left)`: if `app.prefs().drag_and_drop && dragging`, executes the drop (`place`/`move`/`swap`) on the hovered target and clears drag + active state; otherwise leaves click-activate state intact!
- **Alternatives Considered:** Always-on drag-and-drop (explicitly rejected in Wave 8 `D-002`); losing active selection whenever Inspector is clicked (breaks editing an active widget).

### 4. Unified Keyboard & Mouse Input Router (`src/tui/input.rs`)
- **Choice:**
  - Single `TextCapture` state on `WorkbenchApp` (`None`, `GallerySearch`, `InspectorText { row_index }`, `InspectorHexColor { row_index }`, `TitleSeparator`, `TitleMaxLength`) with buffer string so `app.is_text_input_active()` is checked BEFORE all navigation, `1`–`4` section focus, and `q` quit hotkeys.
  - Section focus (`1`–`4`) updates `app.focused_section`; focusing `3` on narrow viewports opens `inspector_overlay_open = true`; pressing `Esc` cancels text capture -> clears active mouse selection -> closes overlay Inspector (in priority order).
  - Vim navigation (`h`/`j`/`k`/`l`, `g`/`G`) mirrors arrow keys/Home/End across:
    - `[1]` TopStrip: `h`/`l` switches tabs, `j`/`k` cycles mock scenarios.
    - `[2]` MainPane (Gallery): `h`/`j`/`k`/`l` moves 2D across `gallery_columns`, `g`/`G` jumps first/last tile, `/` activates search, `c` cycles category, `Enter` activates/adds tile.
    - `[3]` Inspector: `j`/`k` moves focused row, `g`/`G` top/bottom, `h`/`l` adjusts enums/ints/colors, `Enter`/`Space` toggles bool/multiselect/hide rule or starts text/hex capture or triggers action button.
    - `[4]` BottomBar: `h`/`l` selects widget on current line, `j`/`k` switches selected line, `[`/`]` or `Shift+Left`/`Shift+Right` reorders selected widget left/right via `mutate_config`, `Delete`/`Backspace` removes selected widget, `Enter` opens widget in Inspector.
  - Scroll wheel (`ScrollUp`/`ScrollDown`) checks which rect (`main_pane`, `inspector_pane`, `bottom_bar`) contains `(column, row)` and scrolls ONLY that pane.
- **Alternatives Considered:** Scattering key handlers across `mod.rs`, `gallery.rs`, and `inspector.rs` (creates hotkey collisions and inconsistent text-input suppression).

## Risks / Trade-offs

- **Mouse click + opt-in drag interaction conflict** -> Mitigated by only activating drag execution when `drag_and_drop == true` AND an actual `Drag(Left)` event moved to a distinct target before `Up(Left)`; a stationary click (`Down` -> `Up`) cleanly performs click-activate without accidental self-drop.
- **Narrow `80x24` overlay Inspector obscuring Gallery** -> Mitigated by keeping `title_bar` and `bottom_bar` outside the overlay rect (`overlay` sits strictly inside `middle_area`) and dismissing cleanly with `Esc` or `Tab`.
- **Large Inspector option lists overflowing short viewports** -> Mitigated by flat `InspectorRow` scrolling with `scroll_offset` tracking focused row and supporting hovered-pane mouse-wheel scroll.
