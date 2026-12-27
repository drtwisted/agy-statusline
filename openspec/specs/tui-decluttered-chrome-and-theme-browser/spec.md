# tui-decluttered-chrome-and-theme-browser Specification

## Purpose

Defines the Phase 1 decluttered TUI layout and chrome contract: single-row `[1]` top navigation bar, breakpoint-free `[2]`/`[3]` pane titles preserving `[1]`–`[4]` focus prefixes, and consolidated `[4] Live Preview` dock hosting clickable `Mock: < Scenario >` cycling and the adaptive `Title:` preview row.

## Requirements

### Requirement: Single-row top navigation bar and breakpoint-free pane borders
`WorkbenchLayout` and `render_chrome` SHALL allocate Row 0 to a 1-row `1` navigation strip (`1` focus pill, tabs `Status Line`, `Window Title`, `Themes`, `Host: agy`, dirty `•`, optional overflow badge, and right-aligned `Settings`), using tight `label + 2` rounded caps on solid-fill pills under Nerd Font ON while keeping all hit rects aligned across `160x45` down to `40x12`.

#### Scenario: Verifying 1-row top header, reclaimed workspace rows, and clean pane titles
- **WHEN** `WorkbenchLayout::compute_for_frame` and `render_chrome` run at `160x45`, `120x35`, `80x24`, `60x20`, and `40x12` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** `layout.top_strip` occupies `y == 0, height == 1`, `middle_area` starts at `y == 1` (or `y == 2` with degraded banner), `1`–`4` focus prefixes appear on all four sections, `2`/`3` titles omit breakpoint debug labels, and solid-fill pills (`1`, active tab, open `Settings`, and badges) render tight `U+E0B6`/`U+E0B4` caps with zero inner spaces when Nerd Font is ON and aligned hit rects in both modes

### Requirement: Live Preview dock Mock cycle selector and adaptive Title row
The `4 Live Preview` dock SHALL host a fixed 22-col full Mock selector (`"Mock: "` + `"‹"` + tight-capped 14-col centered scenario badge + `"›"`), a tight-capped clickable Reference toggle (`Title Ref` / `Bar Ref`, omitting caps only when width `< label + 2`), tight-capped line action buttons (`+Line`, `-Line`, `Clone`, `Clear` and compact forms), and tab-isolated previews while keeping `middle_area.height >= 3` at `40x12`.

#### Scenario: Clicking Mock cycle controls and adapting Title preview across viewport heights
- **WHEN** the user clicks `mock_next_rect` or `mock_prev_rect` inside `4` (or presses `m`/`M`), switches between `Status Line` and `Window Title` tabs, toggles read-only Reference via `v` or click, and renders at `160x45`, `80x24`, `40x16`, and `40x12` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** `app.mock_scenario` advances or rewinds cleanly with `"High Context"` and `"Tool Confirm"` fitting inside the fixed 14-col tight-capped Mock badge without shifting adjacent arrows or Reference toggle, Reference and line action pills render tight rounded caps when width >= `label + 2` (omitting caps cleanly on 2-col `●R`/`○R`), Window Title strip chips and `PLACE @ N` badges use tight rounded caps, tab previews remain isolated, no `bottom_header` hit rects overlap, and `middle_area.height >= 3` holds across all sizes

#### Scenario: Auto-revealing read-only Title Ref on Themes for title-affecting scopes
- **WHEN** the user opens `Themes`, selects a preset with a paired window title under `Lines + Title` or `Full` scope, and later switches scope to `Lines Only` or switches tabs away from `Themes`
- **THEN** `4 Live Preview` auto-reveals the dimmed read-only `Ref Title` row with a tight-capped `● Title Ref (auto)` indicator during staging and automatically collapses it back to the user's manual Reference toggle state upon changing scope or leaving `Themes`

### Requirement: Centralized 1-cell BMP PUA TuiIcons table and Nerd Font TUI chrome
The `tui::icons` module SHALL expose `TuiIcons::for_nerd_font(bool)` providing strictly 1-cell BMP Private Use Area (`U+E000`–`U+F8FF`) glyphs for tabs, search, switches (`U+F205`/`U+F204`), check-circles (`U+F058`/`U+F10C`), pill caps (`U+E0B6`/`U+E0B4`), swatch dots, selection pointers, and host status badges when resolved Nerd Font mode is active, and standard UTF-8 rounded glyphs (`(─●)`/`(○─)`, `◉`/`○`, `◐`, `●`, `▸`, `⌕`) when inactive, keeping all mouse hit rects aligned in both modes.

#### Scenario: Verifying 1-cell width invariants, ASCII fallback determinism, and Nerd Font chrome rendering
- **WHEN** `TuiIcons::for_nerd_font(true)` and `TuiIcons::for_nerd_font(false)` are evaluated and the workbench renders under `NerdFontMode::Off` versus `NerdFontMode::On`
- **THEN** every Nerd Font icon in `TuiIcons::for_nerd_font(true)` has `display_width_plain == 1` and lies in the BMP PUA range (or standard geometric symbol range), `NerdFontMode::Off` renders deterministic UTF-8 rounded glyphs without Nerd Font PUA codepoints, `NerdFontMode::On` renders Nerd Font glyphs without border drift, and top-strip and bottom-header mouse hit rects match rendered widths in both modes

### Requirement: Kind-filtered Themes browser with 5-dot swatches, live Theme BG toggle, and Welcome starter color picker
The `Themes` tab SHALL render tight-capped active kind filter pills (`All`, `Layout`, `Color`, `Compound`), tight-capped active apply scope pills (`Both`, `Status Line`, `Window Title`), right-capped contrast-lifted selected preset rows with inline 5-dot swatches, and a live `Theme BG` toggle (`b` or click), while `Welcome` renders tight-capped `Starter Preset` and `Starter Color` selector pills with nested `cap_bg` blending inside selected rows.

#### Scenario: Filtering by kind, inspecting 5-dot swatches, toggling Theme BG, and composing Welcome starters
- **WHEN** the user cycles `Themes` kind filters via `f`/`F` or clicks filter pills, toggles `Theme BG` via `b` or click, highlights a `Color` or `Compound` preset, and chooses both a starter Layout and a starter Color in `Welcome` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** active Themes kind tabs, active scope pills, and Welcome starter selector pills render tight `U+E0B6`/`U+E0B4` caps (blending `cap_bg` with `Color::DarkGray` on selected Welcome rows), selected Themes preset rows render via `selected_row_line` (applying `lift_selected_row_contrast`, preserving 5-dot swatch backgrounds, and placing `U+E0B4` at `width - 1` under Nerd Font ON), `b` toggles `config.globals.use_theme_bg` live with undo support, and all filter/scope/preset hit rects match rendered bounds

### Requirement: Tight rounded caps on Widget Gallery active filter tab and ACTIVE tile badge
The `Widget Gallery` SHALL render its active category filter chip and any `ACTIVE` tile border badge with tight `U+E0B6`/`U+E0B4` rounded caps under Nerd Font ON and identical `label + 2` width under Nerd Font OFF, keeping `category_rects` aligned with rendered chips.

#### Scenario: Filtering gallery categories and activating a widget tile across Nerd Font modes
- **WHEN** `render_gallery` renders category filter chips and an active tile in `NerdFontMode::On` versus `NerdFontMode::Off`
- **THEN** the active category chip and `ACTIVE` border badge emit tight `U+E0B6`/`U+E0B4` caps with zero inner spaces when Nerd Font is ON and `" <label> "` with zero BMP PUA glyphs when OFF, and every `category_rects` hit rect matches its rendered chip width

### Requirement: Decluttered single-row top navigation bar and clean pane titles
The workbench TUI SHALL collapse top chrome to a single `[1]` navigation row (containing `[1]`, tab pills for `Status Line`, `Window Title`, `Themes`, and `Host: agy`, dirty indicator `*`, and right-aligned `[Settings]`), preserve `[1]`–`[4]` numeric focus prefixes across all four sections, and remove debug breakpoint suffixes like `(Wide Split (3-col))` from `[2]` and `[3]` borders.

#### Scenario: Rendering single-row top navigation and clean section borders
- **WHEN** the workbench renders at `160x45`, `120x35`, `80x24`, `60x20`, or `40x12`
- **THEN** Row 0 contains the `[1]` navigation bar with tabs, dirty indicator when modified, and `[Settings]`, Row 1 begins `[2]` Main Pane (or the optional `F8` degraded banner), `[1]`–`[4]` prefixes remain visible, and `[2]`/`[3]` pane titles omit debug breakpoint suffixes

### Requirement: Consolidated Live Preview dock with compact Mock cycle selector and adaptive Title row
The `[4] Live Preview` dock SHALL host a compact clickable `Mock: < Scenario >` cycle selector (compacting cleanly on narrow/compact widths so hit rects never overlap), `[PREVIEW: ...]` / interaction badges, line action controls, live status bar lines, and an adaptive clickable `Title:` preview row that auto-shows when `height >= 16` and auto-collapses below `16` rows unless `Window Title` is active, guaranteeing `[2]` retains at least 3 rows even at `40x12`.

#### Scenario: Cycling mocks and adapting the Title preview row across terminal sizes
- **WHEN** the user clicks `<` or `>` on `Mock: < Scenario >` inside `[4]` (or presses `m`/`M`) and renders across `160x45`, `80x24`, `40x16`, and `40x12`
- **THEN** both the `Title:` row and status lines re-render immediately for the new scenario, `Title:` renders inside `[4]` at `height >= 16` (preserving click-to-inspect spans) and collapses cleanly below `16` rows on non-`Window Title` tabs, no header hit targets overlap, and `[2]` maintains at least 3 rows at `40x12`

### Requirement: Centralized 1-cell BMP PUA Nerd Font TUI chrome with Settings and Welcome controls
The TUI SHALL provide a centralized `TuiIcons` table using strictly 1-cell BMP Private Use Area glyphs (`U+E000`–`U+F8FF`) across tabs, search, checkboxes, color swatches, and host status badges when resolved Nerd Font mode is active (falling back to plain ASCII when `off`), and expose `Nerd Font` (`Auto | On | Off`) and `Theme BG` (`Transparent | Solid`) controls in `[Settings]` and `[Welcome]`.

#### Scenario: Rendering Nerd Font versus ASCII TUI chrome and toggling controls in Settings and Welcome
- **WHEN** the workbench renders with resolved Nerd Font `false` versus `true` and the user adjusts `Nerd Font` and `Theme BG` in `[Settings]` or `[Welcome]`
- **THEN** resolved `false` renders clean ASCII chrome with deterministic layout widths, resolved `true` renders strictly 1-cell BMP PUA icons with zero border drift, and Settings/Welcome edits immediately update `config.globals.nerd_font` and `config.globals.use_theme_bg` with undo support

### Requirement: Three-kind Themes browser with swatches, filter tabs, and live Theme BG toggle
The `[Themes]` tab SHALL provide clickable `[All]`, `[Layout]`, `[Color]`, and `[Compound]` filter tabs cycled via `f`/`F` (preserving `h`/`l`/`Left`/`Right`/`s` for apply scope), inline 5-dot palette swatches beside `Color` and `Compound` presets, a live `Theme BG` (`Transparent | Solid`) toggle via `b` or click, kind-aware default apply behavior, and starter Layout/Color choices in Welcome.

#### Scenario: Filtering by ThemeKind, viewing swatches, toggling Theme BG, and applying themes
- **WHEN** the user opens `[Themes]`, cycles kind filters via `f`/`F` or clicks filter tabs, toggles `Theme BG` via `b` or click, previews a `Color` preset with 5-dot swatches, and presses `Enter`
- **THEN** the list filters to matching `ThemeKind` presets with accurate counts, inline 5-dot swatches render authentic palette colors, `b` toggles `config.globals.use_theme_bg` live in `[4]`, and applying a `Color` preset updates colors cleanly without emitting a `TitlePreserved` notice

### Requirement: Wave 4 three-phase atomic decomposition
The Wave 4 investigation SHALL decompose implementation into three sequential, independently verifiable Tier 3 phase handoffs carrying the full parent wave prefix: `epic-2-workbench-themes-wave-4-phase-1-chrome-and-preview-dock`, `epic-2-workbench-themes-wave-4-phase-2-nerd-font-tui-and-settings`, and `epic-2-workbench-themes-wave-4-phase-3-themes-browser-and-e2e`.

#### Scenario: Verifying Wave 4 phase handoff scaffolding
- **WHEN** Wave 4 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase changes exist under `openspec/changes/` with `proposal` done, `isPlanningComplete: false`, and concrete file/test verification scopes tied back to `epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux`

### Requirement: Tight-capped Edit and In-Use toggle pill in 4 Live Preview header
The `4 Live Preview` dock `bottom_header` SHALL render a clickable Option A tight-capped `Edit` / `In Use` toggle pill (using `soft_pill_spans`, zero square-bracket chrome, zero BMP PUA when Nerd Font is Off) when in `StatusLine` preview mode, toggled by click or the collision-free `e` hotkey (suppressed during text capture or modals), and compacted cleanly with zero overlap against title, mock selector, reference toggle, and line action buttons across `160x45`..`40x12`.

#### Scenario: Toggling Edit and In-Use mode via hotkey and header pill across responsive sizes
- **WHEN** the workbench renders `4 Live Preview` at `(160, 45)`, `(120, 35)`, `(96, 24)`, `(80, 24)`, `(76, 24)`, `(75, 24)`, `(60, 20)`, `(40, 16)`, and `(40, 12)` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** all `bottom_header` hit rects stay inside `bottom_header` with zero pairwise overlap, clicking the toggle pill or pressing `e` flips `preview_edit_mode` and re-renders `[4]` immediately, and `NerdFontMode::Off` emits zero `U+E000..=U+F8FF` codepoints

### Requirement: Themes tab Export and Import action controls with Option A rounded chrome
The `Themes` tab action row SHALL expose clickable Option A rounded `Export` (`y` hotkey) and `Import` (`p` hotkey) controls alongside `Apply`, `Revert`, `Reload`, and the `BG` switch, compacting cleanly without overlap or BMP PUA leakage when Nerd Font is Off across `160x45`..`40x12`.

#### Scenario: Triggering Export and Import modals from Themes tab across viewport widths
- **WHEN** the workbench renders the `Themes` tab at `(160, 45)`, `(120, 35)`, `(96, 24)`, `(80, 24)`, `(76, 24)`, `(75, 24)`, `(60, 20)`, `(40, 16)`, and `(40, 12)` under `NerdFontMode::On` and `NerdFontMode::Off`, and the user clicks Export/Import or presses `y`/`p`
- **THEN** all action-row hit rects stay inside the row with zero pairwise overlap, `NerdFontMode::Off` emits zero `U+E000..=U+F8FF` codepoints, and activating Export or Import opens the corresponding Option A rounded modal

### Requirement: Option A rounded Theme Export modal with OSC 52 copy and JSON export
The Theme Export modal SHALL render via `rounded_block`, `split_form_row_line`, and fixed-slot `action_button_slot_spans` (`fixed_slot = true`), exporting either the active configuration or selected catalog preset with a live `agyt1z:` preview, best-effort OSC 52 copy on `( Copy Share )`, and `.json` file export on `( Save .json )`.

#### Scenario: Exporting selected preset or active config via OSC 52 copy and JSON file
- **WHEN** the user opens Theme Export on `Themes`, toggles between `Active Config` and `Selected Preset`, activates `( Copy Share )`, and writes a `.json` file via `( Save .json )`
- **THEN** the modal displays a valid live `agyt1z:` token, queues an OSC 52 (`\x1b]52;c;<std-b64>\x07`) sequence on the isolated terminal output hook with a status toast, writes a valid preset `.json` to disk, and maintains zero horizontal button jitter and PUA-free Nerd Font Off parity

### Requirement: Option A rounded Theme Import modal with collision warning, safety gate, and catalog reload
The Theme Import modal SHALL accept a pasted `agyt1z:` string or `.json` file path, provide an editable `ID` row with inline collision warnings, gate `custom_command` payloads behind a confirmation view defaulting to `( Cancel )`, and offer fixed-slot `( Save to Themes )` and `( Save & Apply )` actions that write `<config-dir>/presets/<id>.json` and reload the catalog immediately.

#### Scenario: Importing a theme string into presets and applying with single-step undo
- **WHEN** the user enters a valid `agyt1z:` share string or `.json` path into Theme Import, inspects or edits `ID` (observing collision warnings if matching an existing user or built-in preset), confirms any `custom_command` safety gate when present, and selects `( Save to Themes )` or `( Save & Apply )`
- **THEN** `<config-dir>/presets/<id>.json` is written atomically, `reload_themes_catalog` adds and highlights the saved preset in `Themes`, and `( Save & Apply )` updates `app.config` as one undoable `HistoryStack` mutation while preserving `_local` metadata

### Requirement: Surface and Surface Alt swatches in Themes detail pane
The `Themes` tab SHALL preserve compact 5-dot semantic accent swatches on preset list rows and SHALL display `Surface` and `Surface Alt` swatch indicators in the `Themes` detail pane whenever the highlighted preset carries `palette.surface` or `palette.surface_alt`, maintaining zero BMP PUA leakage under `NerdFontMode::Off` across `160x45`..`40x12`.

#### Scenario: Inspecting a Color or Compound preset with surface tokens in Themes
- **WHEN** the user highlights a built-in `Color` or `Compound` preset (such as `kanagawa-wave`, `catppuccin-pilled`, or `kanagawa-powerline`) in the `Themes` tab under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** list rows retain compact 5-dot semantic swatches without overflow, the detail pane renders labeled `Surface` and `Surface Alt` color swatches alongside `[4] Live Preview`, and `NerdFontMode::Off` emits zero `U+E000..=U+F8FF` codepoints
