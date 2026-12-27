# tui-symbol-picker-and-preview-modes Specification

## Purpose

Defines the reusable Option A rounded Symbol Picker modal for the interactive workbench TUI, covering categorized symbol browsing with availability-aware Nerd Font tab and PUA-free parity, live keyword search, custom entry, Default/None quick actions, staged live preview, and undoable commit across `160x45`..`40x12`.

## Requirements

### Requirement: Reusable Option A rounded Symbol Picker modal chrome and layout
The workbench TUI SHALL render the Symbol Picker modal using `BorderType::Rounded` (`╭─╮╰─╯`) with zero square-bracket chrome, tight `label + 2` pill tabs (`cap_bg`-blended when nested), uniform `display_width_plain`-aware 2D grid cells, a live staged-symbol readout, and fixed-slot (`label + 4`) modal action buttons across `160x45`..`40x12`.

#### Scenario: Rendering modal chrome and uniform grid alignment across viewports
- **WHEN** the Symbol Picker modal opens and renders at `(160, 45)`, `(120, 35)`, `(96, 24)`, `(80, 24)`, `(76, 24)`, `(75, 24)`, `(60, 20)`, `(40, 16)`, and `(40, 12)`
- **THEN** the modal draws a `BorderType::Rounded` frame with tight `label + 2` active tab pills, uniform non-overlapping grid cell hit rects (so 2-cell emojis and 1-cell symbols share identical column pitch without border drift), aligned fixed-slot `( Apply )` / `( Cancel )` hit rects, and zero square-bracket chrome while keeping `[4] Live Preview` visible on standard heights

### Requirement: Availability-aware Nerd Font tab and PUA-free parity
When Nerd Font is active, the Symbol Picker SHALL expose `Caps`, `Nerd Font`, `Emoji`, and `Symbols` tabs with Powerline PUA glyphs inside `Caps`. When Nerd Font is disabled, it SHALL hide the `Nerd Font` tab and exclude BMP PUA (`U+E000..=U+F8FF`) codepoints from `Caps` and modal chrome.

#### Scenario: Comparing Nerd Font On versus Off tab visibility and PUA-free output
- **WHEN** the Symbol Picker opens under `NerdFontMode::On` versus `NerdFontMode::Off` across `160x45`..`40x12`
- **THEN** `NerdFontMode::On` displays `Caps`, `Nerd Font`, `Emoji`, and `Symbols` tabs with PUA Powerline caps available inside `Caps`, whereas `NerdFontMode::Off` hides the `Nerd Font` tab from both rendering and tab cycling, falls back to `Emoji` for icon targets, and emits zero `U+E000..=U+F8FF` codepoints

### Requirement: Smart default tab selection by target kind
When opened, the Symbol Picker SHALL select its initial active tab by target kind and Nerd Font availability: `Caps` for cap and separator targets, `Nerd Font` for icon/glyph targets when Nerd Font is active, and `Emoji` for icon/glyph targets when Nerd Font is disabled.

#### Scenario: Opening Symbol Picker for cap versus icon targets
- **WHEN** the Symbol Picker opens for a cap/separator target (`InspectorWidgetCap`, `InspectorWidgetSeparator`, `GlobalCap`, `GlobalDefaultSeparator`) versus an icon/glyph target (`InspectorOptionGlyph`) under Nerd Font On and Off
- **THEN** cap and separator targets open on `Caps`, icon targets open on `Nerd Font` when Nerd Font is On, and icon targets open on `Emoji` when Nerd Font is Off

### Requirement: Live search filtering, custom text input, and Default/None quick actions
The Symbol Picker SHALL support `/` live keyword filtering across visible tabs, `c` direct custom symbol entry (sanitizing control characters), and `( Default )` / `( None )` quick actions that distinguish inheriting or restoring a default from explicitly suppressing a symbol.

#### Scenario: Searching, entering custom text, and invoking Default and None quick actions
- **WHEN** a user filters symbols with `/`, enters an arbitrary string via custom entry (`c`), or activates `( Default )` or `( None )`
- **THEN** `/` narrows the visible grid dynamically by ASCII keyword/name while respecting Nerd Font Off PUA exclusion, custom entry stages the typed string safely, and `( Default )` / `( None )` stage target-appropriate inheritance (`None` on per-widget/option targets, default separator on global separator) or suppression (`Some("")` on per-widget/option targets, `None` on global cap/separator)

### Requirement: Non-destructive live preview staging and single undoable commit
While the Symbol Picker is open, all staged edits SHALL render through `WorkbenchApp::effective_preview_config()` without mutating `config`, dirty state, or undo history. Confirming via `( Apply )` or `Enter` SHALL commit one undoable mutation on `HistoryStack`, while `( Cancel )` or `Esc` SHALL discard staged edits.

#### Scenario: Staging live preview, applying with single undo, and cancelling cleanly
- **WHEN** a user opens the Symbol Picker on a placed widget or global target, previews multiple symbols, confirms `( Apply )`, triggers Undo (`Ctrl+Z`), and separately opens and cancels via `Esc` or the top-right close pill
- **THEN** `config` remains untouched until `( Apply )`, `effective_preview_config()` reflects every staged selection, `( Apply )` records exactly one undo entry (or zero when unchanged) that `Ctrl+Z` reverts completely, and cancelling restores the original preview with zero history entries

### Requirement: Borderless clean margin around Property Inspector widget live preview
The Property Inspector SHALL frame the inspected widget's live preview with a borderless clean margin—1 blank row above, 1 blank row below, and a 2-column horizontal inset—separating the preview cleanly from the header label and the split-edge form rows below, while collapsing margins gracefully below 10 rows down to `40x12` and rendering against `effective_preview_config().globals`.

#### Scenario: Standard viewports show padded preview and tight viewports collapse cleanly
- **WHEN** the Property Inspector renders at `(160, 45)`, `(120, 35)`, `(80, 24)`, and `(40, 12)` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** standard viewports render a blank row above and below the horizontally inset preview (showing live staged Symbol Picker and Color Picker globals), tight viewports (`height < 10`) collapse spacing cleanly without overlapping form rows, and all Inspector row hit rects remain aligned

### Requirement: Opt-in RenderOptions edit_mode placeholder rendering
`RenderOptions` SHALL expose an opt-in `edit_mode: bool` field defaulting to `false` (preserving piped CLI output untouched) with `with_edit_mode(bool)`. When enabled, layout SHALL render clickable `flex_spacer` guides, dimmed hidden-widget ghost chips, and dimmed explicit `separator` chips with genuine `WidgetHitSpan`s, zero BMP PUA codepoints, and overflow priority dropping ghosts before visible widgets.

#### Scenario: Rendering Edit mode guides and ghost chips with strict width bounds
- **WHEN** `render_status_line` runs with `edit_mode: true` on a line containing a `flex_spacer`, an explicit `separator`, and a hidden widget across wide and narrow widths (including `40` cols)
- **THEN** wide layouts show the expanding flex guide (`⇠── flex ──⇢` / `⇠─↔─⇢` / `↔`), dimmed ghost chip (`◌ <short>`), and dimmed separator chip (`◌ sep`) with genuine `WidgetHitSpan`s and zero BMP PUA codepoints, narrow layouts strictly preserve `display_width <= max_width` dropping ghost chips before real visible widgets, and `edit_mode: false` omits all edit-only guides and chips

### Requirement: Live Preview Edit mode default with full interaction parity
`WorkbenchApp` SHALL default `[4] Live Preview` to **Edit mode** (`preview_edit_mode = true`), passing `.with_edit_mode(app.preview_edit_mode)` only for StatusLine preview rendering (keeping `Title` rendering and piped CLI at `edit_mode: false`), and SHALL support click-to-inspect, click-to-swap, `[`/`]` reorder, and delete on Edit-mode `flex_spacer` guides, hidden-widget ghost chips, and explicit `separator` chips via `WidgetHitSpan`.

#### Scenario: Inspecting, swapping, reordering, and deleting Edit-mode items
- **WHEN** `[4] Live Preview` renders a line containing a `flex_spacer`, an explicit `separator`, and a `hide_when`-hidden widget in default Edit mode
- **THEN** clicking each item inspects it in the Property Inspector, drag/swap and `[`/`]` reorder move it cleanly on the line, delete removes it as an undoable edit, and switching to In-Use mode hides all edit-only guides and chips immediately

### Requirement: Wave 2 three-phase atomic decomposition
Wave 2 (`epic-5-themes-and-caps-wave-2-pickers-and-preview-ux`) SHALL decompose into three sequential, independently verifiable Tier 3 phase handoffs preserving the full wave prefix: `epic-5-themes-and-caps-wave-2-phase-1-symbol-picker-modal`, `epic-5-themes-and-caps-wave-2-phase-2-inspector-settings-caps-and-preview-spacing`, and `epic-5-themes-and-caps-wave-2-phase-3-live-preview-edit-and-in-use-modes`.

#### Scenario: Verifying Wave 2 phase handoff scaffolding
- **WHEN** Wave 2 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase handoffs exist under `openspec/changes/` with `proposal` done, `isPlanningComplete: false`, and concrete file/test scopes tied back to Wave 2

### Requirement: Custom single-symbol Apply Mode toggle in SymbolPicker for global caps
When `SymbolPicker` opens for `SymbolPickerTarget::GlobalCap`, it SHALL render a compact Option A pill `Apply Mode` toggle (`This Edge` | `Mirror Pair` | `Cutout Both` | `Chained`) cycled via `m` or mouse click with zero modal nesting, staging the resulting cap/join shape live via `effective_preview_config()` and committing one undoable `HistoryStack` mutation on `( Apply )` / `Enter`.

#### Scenario: Applying a custom single glyph as Mirror Pair, Cutout Both, or Chained in SymbolPicker
- **WHEN** the user opens `SymbolPicker` from Settings `Start Cap` or `End Cap`, cycles `Apply Mode` across `This Edge`, `Mirror Pair`, `Cutout Both`, and `Chained`, selects a glyph, previews live in `[4] Live Preview`, confirms `( Apply )`, and presses `Ctrl+Z`
- **THEN** `Mirror Pair` sets `(sym, mirror_cap_str(sym))`, `Cutout Both` sets `(sym, sym)`, `Chained` sets `cap_join: Chained` with `end_cap: sym` and `start_cap: None`, `[4] Live Preview` reflects each staged mode non-destructively, `( Apply )` records one undoable commit, and `NerdFontMode::Off` emits zero BMP PUA codepoints
