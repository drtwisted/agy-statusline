# interactive-workbench-tui Specification

## Purpose

Defines the interactive, mouse-and-keyboard Live Workbench TUI (`F1`–`F10`) for `agy-statusline`, including responsive split-pane layout, live-preview multi-column widget gallery, schema-driven property inspector, click-to-activate and hover-to-place/swap editing, vim and number-key navigation, dedicated Settings and Welcome windows, non-destructive Themes preview, Antigravity host integration, portable import/export, and Safe Config Recovery.

## Requirements

### Requirement: Isolated panic-safe TUI terminal lifecycle and CLI wiring
The workbench TUI SHALL isolate all terminal raw-mode, alternate-screen, and SGR mouse-capture calls strictly inside the TUI module, restore normal terminal state on normal exit or panic via an RAII guard, and receive `--config` path overrides and environment context from the CLI entrypoint.

#### Scenario: Terminal state restores cleanly on exit or panic
- **WHEN** the user exits the workbench normally or an unexpected unwind occurs inside the TUI loop
- **THEN** raw mode is disabled, mouse capture is disabled, and the alternate screen is exited before returning control to the shell

#### Scenario: Piped invocations remain free of TUI side effects
- **WHEN** `agy-statusline` runs in piped `statusLine` or `--title` mode
- **THEN** no TUI terminal initialization, raw-mode calls, or mouse-capture sequences execute

### Requirement: Responsive split-pane workbench layout and live preview chrome
The workbench SHALL render a Top Window Title preview, Top Mode/Mock State strip (`[Status Line]`, `[Window Title]`, `[Themes]`, `[Host: agy]`, plus 5 mock scenarios), responsive middle workspace, Bottom Status Line preview with line actions, and Footer bar across column breakpoints (`>=150` 3-col split, `100..149` 2-col split, `70..99` 2-col + overlay Inspector, `<70` 1-col + overlay, `<40x12` resize guard).

#### Scenario: Switching mock state updates all live previews simultaneously
- **WHEN** the user switches the Mock State from `Working` to `High Context`
- **THEN** the Top Window Title preview, every visible Widget Gallery tile preview, the Property Inspector preview, and the Bottom Status Line preview re-render immediately against `MockScenario::HighContext`

#### Scenario: Narrow terminal collapses Inspector without hiding preview bars
- **WHEN** the terminal resizes to `80x24` and the user selects a widget
- **THEN** the Gallery renders in 2 columns and the Property Inspector opens as a dismissible overlay (`Esc`/`Tab`) while keeping the Top Window Title and Bottom Status Line previews visible

### Requirement: Multi-column live-preview widget gallery with search and category filtering
The workbench SHALL render a multi-column Widget Gallery where each tile displays the widget name alongside its live rendered preview, supporting instant `/` fuzzy/substring search over widget names and keywords, category filtering, and scroll-wheel navigation.

#### Scenario: Filtering gallery tiles by query and category
- **WHEN** the user types `/git` or selects the `Git` category filter in the Widget Gallery
- **THEN** only matching Git widgets remain visible with their live previews updated for the active mock scenario

### Requirement: Schema-driven Property Inspector, Window Title editing, and v2 extension slots
The Property Inspector SHALL dynamically render interactive controls from each widget's `OptionDescriptor` metadata (`Bool`, `Enum`, `MultiSelect`, `Int`, `Text`, `Glyph`, `Color` with 16/256/truecolor picker), common styling (`fg`, `bg`, `bold`, `dim`, `raw`, `merge`, `padding`, `number_format`, `E7` `hide_when`), `+ Add` / `Apply` / `Remove` actions, Window Title editing (`title.widgets`, `title.separator`, `title.max_length`), and clean read-only v2 extension slots (`E4`, `E8`, `D4`).

#### Scenario: Editing a widget option updates live previews immediately
- **WHEN** the user toggles bold or changes a widget's color or option inside the Property Inspector
- **THEN** the Inspector preview and Bottom Status Line (or Window Title) preview update immediately and push the prior state onto the undo stack

### Requirement: Click-activate, hover-place-or-swap mouse interaction and opt-in drag-and-drop
The workbench SHALL use click-to-activate plus hover-to-place/swap as the primary mouse placement and reordering model: clicking a bar widget or gallery tile activates it, hovering an empty slot or another widget shows a placement or swap indicator, clicking executes the action, and clicking the active element again or pressing `Esc` deselects it; experimental drag-and-drop SHALL be disabled by default and opt-in with a terminal-flakiness note.

#### Scenario: Click-activate, hover swap indicator, and click to swap bar widgets
- **WHEN** the user clicks widget A on the Bottom Status Line preview, hovers over widget B, and clicks widget B
- **THEN** widget A enters active state on the first click, widget B displays a swap indicator on hover, and the second click swaps A and B and clears active state

#### Scenario: Hovering an empty slot places an active element and clicking active element again deselects
- **WHEN** an element is active and the user hovers over an empty insertion slot or line and clicks, versus clicking the active element again or pressing `Esc`
- **THEN** clicking the empty slot places or moves the element into that slot, whereas clicking the active element again or pressing `Esc` deselects without mutating the layout

#### Scenario: Inspector controls remain clickable while an element is active
- **WHEN** a widget is active and the user clicks a property toggle or color picker inside the Property Inspector
- **THEN** the Inspector control applies normally without triggering a layout swap or placement

### Requirement: Vim-like hjkl navigation and number-key quick section focus
The workbench SHALL provide complete keyboard parity including vim-like `h`/`j`/`k`/`l` directional navigation (plus `g`/`G` top/bottom) alongside arrow keys, `[`/`]` (or `Shift+Left`/`Shift+Right`) widget reordering, and number keys `1`–`4` to immediately focus numbered workbench sections whenever a text input is not capturing keystrokes.

#### Scenario: Number keys focus workbench sections and hjkl navigates within them
- **WHEN** no text input is active and the user presses `2` followed by `l` and `j`, then presses `4` and `]`
- **THEN** section `[2]` (Widget Gallery) gains focus, selection moves right and down in the 2D tile grid, section `[4]` (Bottom Preview Bar) then gains focus, and the selected widget shifts one slot right

#### Scenario: Text input suppresses navigation hotkeys
- **WHEN** the Gallery search bar or a text/hex Inspector field is focused for typing
- **THEN** typing `h`, `j`, `k`, `l`, or digits `1`–`4` inserts literal characters into the input instead of changing section focus or moving selection

### Requirement: Dedicated Settings window for workbench preferences and E9 global styling
The workbench SHALL provide a dedicated Settings window (opened via `,` or `[Settings]`) managing both local Workbench Preferences stored under `Config.extra["_local"]["workbench"]` (`welcome_dismissed`, `drag_and_drop` with terminal-flakiness note, `hover_feedback`) and Global Status Line Styling (`E9`: `default_padding`, `default_separator`, `color_level`, `number_format`, `global_bold`, `minimalist`, `inherit_colors`, global `fg`/`bg`).

#### Scenario: Toggling local workbench preferences preserves portable export cleanliness
- **WHEN** the user enables experimental drag-and-drop or toggles `welcome_dismissed` in the Settings window and saves, then exports portable JSON
- **THEN** the local preferences persist in `settings.json` under `_local.workbench` and are automatically stripped by portable export

#### Scenario: Editing E9 global styling in Settings updates live preview and supports undo
- **WHEN** the user changes `default_separator`, `minimalist`, or global `fg` in the Settings window
- **THEN** the live Bottom Status Line preview updates immediately and `Ctrl+Z` reverts the change

### Requirement: Welcome startup window with upfront setup options
The workbench SHALL display a Welcome window on startup whenever `_local.workbench.welcome_dismissed` is `false`, presenting a welcome message, upfront setup options (starter preset quick-pick with live preview, opt-in experimental drag-and-drop toggle with flakiness note, optional `agy` hook setup toggles), and a `"Don't show again"` checkbox unchecked by default, without repeating a Welcome launcher elsewhere in the main chrome.

#### Scenario: Welcome window shows on startup with unchecked dismiss box by default
- **WHEN** the workbench starts with default or non-dismissed `_local.workbench` preferences
- **THEN** the Welcome window opens with `"Don't show again"` unchecked, allowing upfront preset, drag-and-drop, and hook choices before entering the workbench

#### Scenario: Checking Don't show again suppresses future Welcome popups until re-enabled in Settings
- **WHEN** the user checks `"Don't show again"` in the Welcome window and dismisses it, then relaunches the workbench
- **THEN** the workbench opens directly without the Welcome window unless the user unchecks the corresponding preference in the Settings window

### Requirement: Themes tab non-destructive live preview, Host tab, and Import/Export modal
The workbench SHALL provide a `[Themes]` tab with non-destructive live preview (`[PREVIEW: <name>]` badge, `PresetApplyScope` selector, undoable Apply, auto-revert on leave), a `[Host: agy]` tab managing `statusLine`/`title` hooks and diagnostics via Wave 4, and an Import/Export modal enforcing Wave 2 v2 `custom_command` safety confirmation.

#### Scenario: Previewing a theme does not mutate config until applied
- **WHEN** the user highlights a preset in `[Themes]` and switches back to `[Status Line]` without pressing `Apply`
- **THEN** the Bottom Status Line and Top Title previewed the preset while highlighted and automatically restored the prior working configuration upon leaving `[Themes]`

#### Scenario: Importing a config containing v2 custom_command requires safety confirmation
- **WHEN** the user imports a JSON file containing a `custom_command` definition via the Import modal
- **THEN** the modal lists all `ImportSafetyWarning` locations and refuses to apply the import until the user explicitly confirms

### Requirement: Bounded undo/redo, dirty quit guard, and F8 Safe Config Recovery UX
The workbench SHALL maintain a bounded `Config` undo/redo stack (depth 100), prompt with a quit guard (`[Save & Quit]`, `[Discard & Quit]`, `[Cancel]`) when exiting with unsaved changes, and surface a persistent `F8` degraded-config banner with a mandatory `.corrupt.<timestamp>.bak` overwrite confirmation modal before saving over a malformed file.

#### Scenario: Saving over a degraded config requires explicit backup-and-overwrite confirmation
- **WHEN** the workbench loaded a malformed `settings.json` in `ConfigStatus::Degraded` mode and the user presses `Ctrl+S`
- **THEN** the persistent `F8` banner stays visible and Save opens a mandatory confirmation modal offering `[Backup & Overwrite]`, `[Export Copy Instead]`, and `[Cancel]` before calling `save_config` with `allow_overwrite_corrupt: true`

### Requirement: Atomic 5-phase decomposition for Wave 8 implementation
Wave 8 implementation SHALL be decomposed into five sequential, independently testable child OpenSpec changes: `wave-8-phase-1-tui-shell-state-and-layout`, `wave-8-phase-2-gallery-inspector-and-mouse-interaction`, `wave-8-phase-3-settings-window-and-workbench-prefs`, `wave-8-phase-4-welcome-themes-host-and-dialogs`, and `wave-8-phase-5-e2e-verification-and-tui-polish`.

#### Scenario: All five Wave 8 phase handoffs exist in dependency order
- **WHEN** Wave 8 planning completes and `openspec list --json` is inspected
- **THEN** all five `wave-8-phase-*` proposal-only handoff changes are listed and tracked in `openspec/changes/wave-8-interactive-workbench-tui/tasks.md`
