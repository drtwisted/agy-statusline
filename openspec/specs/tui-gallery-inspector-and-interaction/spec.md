# tui-gallery-inspector-and-interaction Specification

## Purpose

Defines the multi-column live-preview Widget Gallery, schema-driven Property Inspector, Window Title editing, click-activate and hover-place-or-swap mouse model, opt-in experimental drag-and-drop, and vim/number-key keyboard interaction for `agy-statusline`'s interactive workbench TUI.

## Requirements

### Requirement: Multi-column live-preview Widget Gallery with search and category filtering
The workbench SHALL render a responsive multi-column Widget Gallery populated from `WidgetRegistry::with_builtins()`, displaying each widget's name and live rendered preview under the active `MockScenario`, with `/` fuzzy/substring search, `WidgetCategory` filtering, and scroll-wheel navigation.

#### Scenario: Filtering gallery tiles by search query and category
- **WHEN** the user activates `/` search and types `git` or selects the `Git VCS` category filter in the Widget Gallery
- **THEN** only matching Git widgets remain visible in the grid with their live previews rendered against the active `MockScenario`

#### Scenario: Switching mock scenario updates all visible gallery tile previews
- **WHEN** the active `MockScenario` changes from `Working` to `Error` while the Widget Gallery is visible
- **THEN** every visible gallery tile re-renders its live preview immediately against `MockScenario::Error`

### Requirement: Schema-driven Property Inspector with color picker and E7 hide rules
The Property Inspector SHALL dynamically generate interactive controls from each widget's `OptionDescriptor` metadata (`Bool`, `Enum`, `MultiSelect`, `Int`, `Text`, `Glyph`, `Color` with 16/256/truecolor picker and hex input), common widget styling, explicit Draft vs. Placed preview headers, `+ Add` actions on Gallery drafts, and `[+ Duplicate]` plus `[Remove]` actions on placed bar and title widgets.

#### Scenario: Editing widget options, colors, and E7 hide rules updates live previews with undo
- **WHEN** the user selects a widget and toggles bold, picks a Basic 16 / ANSI 256 / `#RRGGBB` color, edits a schema option, or toggles a `hide_when` rule in the Property Inspector
- **THEN** the Inspector preview and Bottom Status Line (or Window Title) preview update immediately and push a reversible snapshot onto the undo stack

#### Scenario: Duplicating a placed status bar or title widget in the Inspector
- **WHEN** the user inspects a placed widget (such as a `quota` widget on Line 1 Slot #2 or a title widget at Slot #1) and activates `[+ Duplicate]`
- **THEN** the Inspector header displays `Placed: <Name> (Line 1 #2)` (versus `Draft: <Name> (Gallery)` for gallery drafts), activating `[+ Duplicate]` inserts an identical clone at `widget_index + 1` via an undoable mutation, and selection/Inspector focus advance directly to the new copy

#### Scenario: Narrow viewports display Inspector as a dismissible overlay
- **WHEN** the viewport is `80x24` (`70..=99` cols) and the user selects a widget from the Gallery or Bottom Preview Bar
- **THEN** the Property Inspector opens as an overlay drawer without hiding the Top Window Title or Bottom Status Line previews, and pressing `Esc` or `Tab` dismisses it

### Requirement: Window Title tab editing and read-only v2 extension slots
The `[Window Title]` tab SHALL allow adding, reordering, removing, and inspecting `title.widgets` alongside editing `title.separator` and `title.max_length`, and the Property Inspector SHALL render clean read-only v2 extension placeholder slots (`E4` Gradient, `E8` Powerline, `D4` Custom Command).

#### Scenario: Editing Window Title widgets and separator updates the Top Title preview
- **WHEN** the user switches to `[Window Title]`, adds or reorders a widget, or changes `title.separator` or `title.max_length`
- **THEN** `config.title` updates via an undoable mutation and the Top Window Title live preview reflects the change immediately

#### Scenario: Inspector displays read-only v2 extension slots without mutating v1 config
- **WHEN** the user inspects a widget in the Property Inspector
- **THEN** read-only placeholder rows for v2 `Gradient (E4)`, `Powerline (E8)`, and `Custom Command (D4)` are surfaced clearly without altering v1 configuration fields

### Requirement: Click-activate and hover-place-or-swap primary mouse model
The workbench SHALL implement click-activate plus hover-place-or-swap as its primary mouse placement and reordering model: clicking a bar/title widget or gallery tile activates it, hovering an empty slot or another widget displays a place or swap indicator, clicking executes the action with undo, and clicking the active element again or pressing `Esc` deselects it while keeping Inspector controls clickable.

#### Scenario: Click-activate, hover swap indicator, and click executes widget swap
- **WHEN** the user clicks widget A on the Bottom Status Line preview, moves the pointer over widget B, and clicks widget B
- **THEN** widget A enters active state on the first click, widget B displays a swap indicator while hovered, and the second click swaps A and B, records an undo snapshot, and clears active state

#### Scenario: Hovering an empty slot places an active element and re-clicking or Esc deselects
- **WHEN** a gallery tile or bar widget is active and the user hovers over an empty slot or line and clicks, versus clicking the active element again or pressing `Esc`
- **THEN** clicking the empty slot places or moves the element into that slot via an undoable mutation, whereas clicking the active element again or pressing `Esc` clears active state without mutating `Config`

#### Scenario: Clicking Property Inspector controls works while an element is active
- **WHEN** a widget is active for placement/swapping and the user clicks a toggle, option, or color control inside the Property Inspector
- **THEN** the Inspector control applies normally without triggering a layout placement or swap

### Requirement: Opt-in experimental drag-and-drop and hovered-pane scroll routing
Experimental mouse drag-and-drop (`Drag(Left)` followed by `Up(Left)`) SHALL be disabled by default and execute only when `_local.workbench.drag_and_drop` is `true`, and mouse scroll wheel events SHALL route to whichever pane is under the pointer.

#### Scenario: Drag-and-drop is ignored by default and active only when opted in
- **WHEN** a `Drag(Left)` and `Up(Left)` sequence moves from widget A to widget B with default preferences (`drag_and_drop = false`) versus with `drag_and_drop = true`
- **THEN** default preferences leave the widget order unchanged, whereas enabling `drag_and_drop` reorders/swaps the widgets via an undoable mutation

#### Scenario: Mouse scroll wheel routes to the hovered pane
- **WHEN** the pointer hovers over the Widget Gallery versus the Property Inspector and `ScrollDown` / `ScrollUp` events arrive
- **THEN** the hovered pane scrolls its own viewport without scrolling unrelated panes

### Requirement: Vim-like hjkl navigation, number-key section focus, and text-input suppression
The workbench SHALL support vim-like `h`/`j`/`k`/`l` navigation (plus `g`/`G` top/bottom) alongside arrow keys, `[`/`]` and `Shift+Left`/`Shift+Right` widget reordering, and number keys `1`–`4` for instant section focus whenever no text input is capturing keystrokes.

#### Scenario: Number keys focus sections, hjkl navigates, and brackets reorder bar widgets
- **WHEN** no text input is active and the user presses `2`, `l`, `j`, then `4`, and `]`
- **THEN** section `[2]` (Widget Gallery) gains focus, selection moves right and down in the 2D tile grid, section `[4]` (Bottom Preview Bar) gains focus, and the selected status bar widget shifts one position right

#### Scenario: Active text input suppresses navigation and section-focus hotkeys
- **WHEN** the Gallery `/` search input or an Inspector text/hex/separator field is actively capturing text
- **THEN** pressing `h`, `j`, `k`, `l`, `q`, or digits `1`–`4` inserts literal characters into the input rather than moving focus, navigating, or quitting

### Requirement: Common Styling label and reset controls for label-capable widgets
The Property Inspector SHALL expose Common Styling `label` and `[Reset label]` controls for widgets whose capabilities declare `supports_label == true` (omitting them for non-label widgets), displaying `[<default> (default)]`, `[(none)]`, `[(hidden)]`, or `[<custom>]` from dynamic `default_label(instance)` lookups across Gallery drafts, Status Line widgets, and Window Title widgets.

#### Scenario: Gating Common Styling label controls by supports_label capability
- **WHEN** the Property Inspector builds rows for a label-capable widget (such as `context_window`, `memory`, `model`, or `tokens`) versus a non-label content/layout widget (`tool_confirmation`, `link`, `custom_text`, `custom_symbol`, `separator`, `flex_spacer`)
- **THEN** Common Styling includes `label` and `[Reset label]` rows for every label-capable widget and omits both rows for every non-label widget, while `context_window` and `session_clock` expose no duplicate `options.label` row

#### Scenario: Displaying dynamic default, none, hidden, and custom label badges
- **WHEN** a label-capable widget is rendered in the Property Inspector with `label: None` and non-empty default `"ctx"`, with `label: None` and empty default `""`, with `label: Some("")` on a non-empty default, with `label: Some("C")`, and during active text capture
- **THEN** the `label` row displays `[ctx (default)]`, `[(none)]`, `[(hidden)]`, `[C]`, and `[<buffer>_]` respectively

#### Scenario: Updating tokens default label badge dynamically when mode changes
- **WHEN** the user inspects a `tokens` widget with `label: None` and cycles its `mode` option across `split`, `total`, `input`, `output`, and `cached`
- **THEN** the Common Styling `label` row dynamically updates its displayed default badge across `[(none)]`, `[tok (default)]`, `[in (default)]`, `[out (default)]`, and `[cached (default)]` without requiring re-selection

### Requirement: Label commit normalization, legacy options.label cleanup, and reset behavior
Editing Common Styling `label` SHALL pre-fill the active effective label in text capture, persist `Some("")` when cleared on a non-empty-default widget, normalize to `None` when committed text equals the widget default, and remove any stale legacy `options["label"]` key; activating `[Reset label]` SHALL restore `instance.label = None` and remove legacy `options["label"]` via an undoable mutation.

#### Scenario: Editing, hiding, and resetting a non-empty default label with undo and redo
- **WHEN** a user inspects a bar widget whose default label is `"ctx"`, activates `label`, commits `"CTX"`, commits an empty buffer `""`, activates `[Reset label]`, and invokes undo and redo
- **THEN** committing `"CTX"` persists `label = Some("CTX")` and updates live previews, committing `""` persists `label = Some("")` (hiding the prefix label without enabling `raw`), `[Reset label]` restores `label = None` (`[ctx (default)]`), and undo/redo cleanly steps back and forward through each state

#### Scenario: Migrating and cleaning up legacy options.label on edit or reset
- **WHEN** a user inspects a `context_window` or `session_clock` widget loaded with `label: None` and legacy `options["label"] = "old"`, then either edits and commits Common Styling `label` or activates `[Reset label]`
- **THEN** opening `label` pre-fills `"old"`, committing a new value stores it in `instance.label` (or `None` if equal to default) while removing `options["label"]`, and activating `[Reset label]` removes `options["label"]` and restores `instance.label = None`

#### Scenario: Editing and clearing a widget whose default label is empty
- **WHEN** a user inspects a widget with empty default label `""` (such as `model`), commits `"AI"`, and later clears the buffer to `""` and commits
- **THEN** committing `"AI"` sets `instance.label = Some("AI")` and displays `[AI]`, and committing `""` normalizes `instance.label` back to `None` (`[(none)]`) because `""` equals the widget's default label

### Requirement: Universal empty-string persistence for OptionText fields with non-empty defaults
Committing an Inspector `OptionText` buffer SHALL remove the option key from `instance.options` only when the committed text equals the option's default value, and SHALL store `Value::String("")` explicitly whenever a non-empty default (such as `cli_version`'s `prefix = "v"`) is cleared to empty.

#### Scenario: Clearing and restoring cli_version prefix through OptionText
- **WHEN** a user inspects `cli_version`, activates its `Prefix` (`OptionText`, default `"v"`), clears the buffer to `""` and commits, and later commits `"v"` again
- **THEN** committing `""` stores `options["prefix"] = Value::String("")` (rendering `2.4.0` without `"v"`), and committing `"v"` removes `"prefix"` from `instance.options` because it matches the default

#### Scenario: Clearing an empty-default OptionText field removes the override key
- **WHEN** a user inspects an `OptionText` field whose default is `""` (such as `custom_text`'s `text` or `link`'s `label`), commits `"HELLO"`, and later commits `""`
- **THEN** committing `"HELLO"` stores `Value::String("HELLO")`, and committing `""` removes the option key from `instance.options` because `""` equals its default

### Requirement: Common Styling label editing, reset, and empty-string text persistence
The Property Inspector SHALL provide Common Styling `label` editing and `[Reset label]` controls for label-capable widgets, and SHALL persist explicit empty strings (`""`) on text and label commits whenever the field's default value is non-empty, removing the override only when the committed text equals the default or when reset.

#### Scenario: Clearing and resetting widget labels and non-empty text options in the Inspector
- **WHEN** a user clears a widget's Common Styling `label` or a non-empty-default `OptionText` field to empty and commits, then resets the label via `[Reset label]`
- **THEN** clearing stores `""` explicitly so the default does not reappear on re-render, and activating `[Reset label]` clears both `instance.label` and any legacy `options["label"]` via an undoable mutation

### Requirement: Property Inspector option description and notice footer
The Property Inspector SHALL reserve a compact dimmed hint/notice footer at the bottom of the Inspector pane when vertical space permits, displaying the selected option's `OptionDescriptor.description` (or contextual guidance for Common Styling and `quota` `window` selection behavior) so users see behavior notices directly inside the editor.

#### Scenario: Displaying option behavior notices when navigating Inspector controls
- **WHEN** the user inspects a `quota` widget in the Property Inspector and moves selection onto the `window` option row (including when `window` is set to `"any"`, `"5h"`, or `"weekly"`)
- **THEN** the Inspector footer renders a clear dimmed notice explaining that `"5h"`/`"weekly"` filter matching windows (hiding when absent in windowed payloads) and `"any"` selects the lowest-remaining bucket in the active family, and updates the Common Styling `label` default badge dynamically as `window` or `selection` changes

### Requirement: Three-state widget Icon selector in Property Inspector (`Default`, `None`, `Custom`)
The Property Inspector SHALL expose widget `Icon` (`OptionGlyph` for key `"icon"`) with three distinct states: `Default` (omitting `options["icon"]`, displaying `Default (<glyph>)` when the inspected widget defines a default Nerd Font icon and Nerd Font mode is active, or `Default` otherwise), `None` (storing `options["icon"] = ""` explicitly so `push_icon_prefix` suppresses any default Nerd Font icon and renders nothing), and `Custom` (storing a non-empty preset or user-entered glyph string).

#### Scenario: Cycling Icon from Default to None suppresses the default Nerd Font symbol
- **WHEN** a user inspects a widget with a default Nerd Font icon (such as `agent_state` or `model`) while Nerd Font mode is enabled, and steps the `Icon` row from `Default` to `None`
- **THEN** the widget stores `options["icon"] = ""` via an undoable mutation, the Inspector row displays `None`, and both the Inspector preview and Live Preview render the widget without any Nerd Font icon prefix

#### Scenario: Stepping Icon back to Default restores automatic Nerd Font fallback
- **WHEN** a user steps a widget's `Icon` row from `None` (or a custom preset) back to `Default`
- **THEN** `options["icon"]` is removed from `instance.options` via an undoable mutation, the Inspector row displays `Default (<glyph>)` when Nerd Font mode is enabled, and the default Nerd Font icon renders again

#### Scenario: Persisting and reloading None versus Default across config save
- **WHEN** a config containing one widget with `Icon = None` (`options["icon"] = ""`) and another with `Icon = Default` (omitted `options["icon"]`) is saved to disk and reloaded
- **THEN** the first widget retains `options["icon"] = ""` (rendering nothing even with Nerd Font enabled) while the second continues to inherit its default Nerd Font icon

### Requirement: Option A rounded gallery cards and color-coded semantic Inspector controls
The Widget Gallery, Property Inspector, and surrounding workbench chrome SHALL render every pane, gallery tile, and Window Title Strip with `BorderType::Rounded`, replace square-bracket chrome with soft pills (with Nerd Font rounded caps on active tabs when enabled), and render Inspector boolean options (`OptionBool`) as color-coded switches, multi-select lists (`OptionMultiSelectItem`, `HideConditionRow`) as color-coded check-circles, and tri-state overrides (`CommonTriBool`) with `◐ Inherit`.

#### Scenario: Rendering Option A rounded gallery cards and semantic Inspector controls
- **WHEN** the workbench renders the `Status Line` and `Window Title` tabs with an inspected widget exposing `OptionBool`, `OptionMultiSelectItem`, `CommonTriBool`, and `HideConditionRow` rows
- **THEN** every pane, gallery tile, and Window Title Strip frame uses rounded borders (`╭─╮╰─╯`), search uses `⌕`, category chips and Inspector action buttons render as soft pills, section headers use `── Title ──`, steppers use `‹ ›`, binary options render as color-coded switches, multi-select and hide-when items render as color-coded check-circles, and tri-state `Inherit` displays `◐`

#### Scenario: Top navigation strip soft pills and hit-target parity across Nerd Font modes
- **WHEN** the workbench renders the `1` top navigation strip, `4` bottom dock line actions, and `·`-delimited footer under `NerdFontMode::Off` versus `NerdFontMode::On` across `40x12`, `60x20`, `80x24`, `120x35`, and `160x45`
- **THEN** top navigation tabs, dirty indicator `•`, `Settings`, and line actions render as soft pills without square brackets (adding 1-cell Nerd Font rounded caps on active tabs when Nerd Font is enabled), all mouse hit rectangles match rendered pill bounds without overlap, and `middle_area.height >= 3` holds across all viewports

### Requirement: Single-row compact color swatch controls in Property Inspector
The Property Inspector SHALL replace the 3-row linear color stepper controls (`ColorMode`, `ColorValue`, `ColorClear`) for widget `fg`, `bg`, and `OptionKind::Color` slots with a single compact rounded swatch row (`<Label>   ● <value>   ( Pick )   ( × )`) that opens the shared Visual Color Picker modal on `Enter`/`Space`/click and clears directly to `Inherit` (`None`) via `Backspace`/`Delete` or clicking `( × )` as an undoable edit.

#### Scenario: Opening the Visual Color Picker or clearing a color directly from an Inspector swatch row
- **WHEN** the user inspects a widget with `fg`, `bg`, or `OptionKind::Color` in the Property Inspector, activates the single color row to pick `#89b4fa` in the modal, and later presses `Backspace` or clicks `( × )` on the row
- **THEN** each color slot occupies exactly one Inspector row displaying its live colored swatch dot and value, confirming in the modal applies `#89b4fa` with undo support, and pressing `Backspace` or clicking `( × )` clears the slot back to `Inherit` (`None`) via an undoable edit

### Requirement: Symbol Picker and per-widget cap/separator controls in Property Inspector
The Property Inspector SHALL open the shared Option A rounded Symbol Picker modal when activating (`Enter`, `Space`, or click) any glyph/symbol row (`OptionGlyph` including `icon`, `custom_symbol`, `separator`, plus Common Styling per-widget `start_cap`, `end_cap`, and `separator` overrides) and SHALL expose per-widget `start_cap_fg` and `end_cap_fg` compact swatch rows opening the shared Visual Color Picker.

#### Scenario: Activating glyph, cap, separator, and cap-color rows in Property Inspector
- **WHEN** a user inspects a widget and activates its `Icon`, `Symbol`, `Start Cap`, `End Cap`, `Separator`, `Start Cap Color`, or `End Cap Color` row
- **THEN** symbol rows open the Option A rounded Symbol Picker modal (supporting `Default`/inherit, `None`/suppress `""`, curated picks, and custom input), color rows open the Visual Color Picker with `( × )` clear parity, and accepted edits commit as undoable mutations on `HistoryStack` while rendering live previews through `effective_preview_config`

#### Scenario: Preserving fast preset stepping and keyboard clear on Inspector symbol rows
- **WHEN** a user presses `h`/`l` or `Left`/`Right` on an `OptionGlyph` row with presets, or presses `Backspace`/`Delete` on a per-widget `Start Cap`, `End Cap`, or `Separator` row
- **THEN** `h`/`l`/`Left`/`Right` cycles presets without opening the modal, and `Backspace`/`Delete` clears the per-widget override back to `None` (inherit global) as an undoable edit

### Requirement: Inspector Option A row styling and Nerd Font Off parity for new cap rows
All new Property Inspector cap, separator, and cap-color rows SHALL render with split-edge form alignment (dimmed `·` leaders when unselected, flush-right controls, zero jitter), right-capped `DarkGray` selected bars with `lift_selected_row_contrast`, zero square-bracket chrome, and zero BMP PUA (`U+E000..=U+F8FF`) codepoints when Nerd Font is Off.

#### Scenario: Rendering new Inspector rows under Nerd Font On and Off
- **WHEN** the Property Inspector renders per-widget `Start Cap`, `End Cap`, `Separator`, `Start Cap Color`, and `End Cap Color` rows at `(160, 45)`, `(120, 35)`, `(80, 24)`, and `(40, 12)` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** unselected rows display dimmed `·` leaders with flush-right controls, selected rows apply `lift_selected_row_contrast` with a right cap when Nerd Font is On, zero square-bracket chrome appears, and `NerdFontMode::Off` emits zero `U+E000..=U+F8FF` codepoints

### Requirement: Borderless clean margin around Property Inspector widget preview
The Property Inspector SHALL frame its top widget live preview with a borderless clean margin—1 blank row above, 1 blank row below, and a 2-column horizontal inset on each side—on viewports with height `>= 10`, collapsing cleanly on shorter heights down to `40x12`, rendering against `effective_preview_config().globals`, and keeping all row hit rects aligned.

#### Scenario: Verifying padded Inspector preview across responsive sizes
- **WHEN** the Property Inspector renders a widget preview at `(160, 45)`, `(120, 35)`, `(80, 24)`, `(60, 20)`, `(40, 16)`, and `(40, 12)` under Nerd Font On and Off
- **THEN** viewports with Inspector inner height `>= 10` display a blank top row, a 2-column horizontally inset preview row using `effective_preview_config().globals`, and a blank bottom row; shorter heights collapse margins without overlap; and clicking any Inspector row or `( × )` clear pill hits the exact rendered row
