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
The Property Inspector SHALL dynamically generate interactive controls from each widget's `OptionDescriptor` metadata (`Bool`, `Enum`, `MultiSelect`, `Int`, `Text`, `Glyph`, `Color` with 16/256/truecolor picker and hex input), common widget styling (`fg`, `bg`, `bold`, `dim`, `raw`, `merge`, `padding`, `number_format`, `E7` `hide_when`), and `+ Add` / `Apply` / `Remove` actions.

#### Scenario: Editing widget options, colors, and E7 hide rules updates live previews with undo
- **WHEN** the user selects a widget and toggles bold, picks a Basic 16 / ANSI 256 / `#RRGGBB` color, edits a schema option, or toggles a `hide_when` rule in the Property Inspector
- **THEN** the Inspector preview and Bottom Status Line (or Window Title) preview update immediately and push a reversible snapshot onto the undo stack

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
