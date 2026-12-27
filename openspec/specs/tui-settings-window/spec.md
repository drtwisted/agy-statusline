# tui-settings-window Specification

## Purpose

Defines the dedicated interactive Settings window for the `agy-statusline` Live Workbench TUI, providing unified keyboard and mouse controls for local `_local.workbench` preferences and `E9` global status line styling (`config.globals`) with live preview feedback, undo/redo support, and portable-export cleanliness.

## Requirements

### Requirement: Dedicated Settings window entry, modal framing, and dismissal
The workbench TUI SHALL provide a dedicated Settings window opened via `,` (when no text input is active) or clicking `[Settings]`, and dismissed via `Esc`, clicking `[Close]`, or pressing `,` again. While open, it SHALL render over the middle workspace so the Bottom Status Line preview stays visible and SHALL trap navigation, click, and scroll events from mutating background selections.

#### Scenario: Opening and closing Settings via hotkey and chrome button
- **WHEN** the user presses `,` or clicks `[Settings]` in the top mode strip, and later presses `Esc` or clicks `[Close]`
- **THEN** the Settings window opens over the middle workspace while keeping the Bottom Status Line preview visible, and closes cleanly without quitting the workbench

#### Scenario: Settings modal keeps underlying workspace isolated
- **WHEN** the Settings window is open and the user navigates with `hjkl`, scrolls the mouse wheel inside the window, or clicks Settings controls
- **THEN** only the Settings window selection, scroll offset, and settings values respond, and underlying Gallery or Bottom Bar selections are not mutated

### Requirement: Local workbench preferences with drag-and-drop caveat and portable-export stripping
The Settings window SHALL expose a Workbench Preferences section backed by `Config.extra["_local"]["workbench"]` with checkboxes for `welcome_dismissed` (`false`), `drag_and_drop` (`false`) accompanied by an explicit terminal/tmux/SSH flakiness caveat, and `hover_feedback` (`true`). Changes SHALL persist across config save/load and be stripped on portable export.

#### Scenario: Toggling local workbench preferences persists locally and strips on portable export
- **WHEN** the user toggles `welcome_dismissed`, `drag_and_drop`, and `hover_feedback` in the Settings window, saves `settings.json`, reloads it, and runs portable export
- **THEN** the toggled values persist under `_local.workbench` on reload and are absent from the exported portable JSON

#### Scenario: Experimental drag-and-drop renders with terminal-flakiness caveat
- **WHEN** the user opens the Settings window and views the Workbench Preferences section
- **THEN** the `Enable experimental mouse drag-and-drop` checkbox appears alongside visible caveat text noting potential flakiness in some terminals, tmux, or SSH

### Requirement: Interactive E9 global status line styling with live preview and undo/redo
The Settings window SHALL present a Global Status Line Styling (`E9`) section editing `config.globals` fields: `nerd_font` (`Auto | On | Off`), `use_theme_bg` (`Transparent | Solid`), `default_padding` (left and right), `default_separator`, `color_level`, `number_format` (mode and decimals), `global_bold`, `minimalist`, `inherit_colors`, and global `fg`/`bg` colors with 16/256/truecolor picker and clear support. Every change SHALL update live preview immediately with undo/redo.

#### Scenario: Editing E9 global styling updates live preview and supports undo/redo
- **WHEN** the user modifies `nerd_font`, `use_theme_bg`, `default_separator`, `minimalist`, `global_bold`, `default_padding`, `color_level`, `number_format`, or global `fg`/`bg` inside Settings
- **THEN** the `[4] Live Preview` dock (and Nerd Font TUI chrome when `nerd_font` changes) updates immediately on the next frame, the dirty indicator appears, and `Ctrl+Z` / `Ctrl+Y` undo and redo the edits accurately

#### Scenario: Global fg and bg colors support 16-color, 256-color, truecolor hex, and clear
- **WHEN** the user switches color picker modes inside Settings to pick a Basic 16 color, an ANSI 256 index, a `#RRGGBB` truecolor hex value, or clears the color
- **THEN** `config.globals.fg` or `config.globals.bg` updates accordingly, invalid hex input displays an error without mutating config, and clearing resets the color to `None`

### Requirement: Read-only v2 global extension slots
The Settings window SHALL display a clean, read-only placeholder row for future v2 global Gradient (`E4`) defaults without mutating `config.globals` or `config.extra`, removing the superseded `Powerline (E8)` placeholder now that Chained Powerline is live via `Element Shape` and `Cap Join`.

#### Scenario: Viewing v2 global placeholders in Settings
- **WHEN** the user scrolls through the Settings window
- **THEN** the read-only placeholder for v2 Gradient (`E4`) is visible without mutating config when activated, and the superseded `Powerline (E8)` placeholder row is no longer shown

### Requirement: Keyboard parity, mouse interaction, text capture safety, and responsive rendering
The Settings window SHALL support `hjkl`/arrow navigation, `g`/`G`, `Enter`/`Space`, `+`/`-`, mouse clicks, and scroll-wheel routing across all supported breakpoints (`160x45`, `120x35`, `80x24`, `60x20`). While an inline Settings text field (`default_separator` or `#RRGGBB` hex) captures keystrokes, literal characters (`h`/`j`/`k`/`l`, `1`–`4`, `,`, `q`) SHALL insert without triggering hotkeys.

#### Scenario: Inline text capture inside Settings suppresses global and modal hotkeys
- **WHEN** the user edits `default_separator` or a `#RRGGBB` global color inside Settings and types characters including `h`, `j`, `k`, `l`, `1`, `,`, or `q`
- **THEN** those characters insert literally into the active input buffer, `Esc` cancels text editing without closing Settings, and `Enter` commits the edited value

#### Scenario: Settings window renders cleanly across responsive breakpoints
- **WHEN** the Settings window is opened at terminal sizes `160x45`, `120x35`, `80x24`, and `60x20`
- **THEN** the window renders without panic or overlap with the Bottom Status Line preview, while viewports below `40x12` continue to display the resize guard

### Requirement: Rounded Settings modal frame and color-coded semantic switches
The Settings overlay SHALL frame its window using `BorderType::Rounded` (`╭─╮╰─╯`) with a clickable soft pill `( × Close )` control, `── Section ──` headers, `‹ ›` value steppers, and color-coded semantic switches for every binary preference and global toggle (`welcome_dismissed`, `drag_and_drop`, `hover_feedback`, `use_theme_bg`, `global_bold`, `minimalist`, `inherit_colors`).

#### Scenario: Rendering Settings overlay with rounded borders and color-coded switches
- **WHEN** the user opens the Settings window via `,` or clicking `Settings` under `NerdFontMode::Off` or `NerdFontMode::On`
- **THEN** the modal border uses rounded corners (`╭─╮╰─╯`), the top-right close control renders as a clickable soft pill `( × Close )`, sections use `── Title ──` dividers, steppers use `‹ ›`, and all binary preferences and global toggles render as color-coded ON/OFF switches with working keyboard and mouse interaction

### Requirement: Single-row compact global color swatch controls in Settings
The Settings window SHALL replace the 3-row linear global color stepper controls (`GlobalColorMode`, `GlobalColorValue`, `GlobalColorClear`) for `config.globals.fg` and `config.globals.bg` with single compact rounded swatch rows (`Global Foreground` and `Global Background`) displaying the live swatch dot, active color label, `( Pick )`, and `( × )`, opening the shared Visual Color Picker modal on activation and clearing directly to `Inherit` (`None`) via `Backspace`/`Delete` or clicking `( × )`.

#### Scenario: Picking and clearing global foreground and background colors in Settings
- **WHEN** the user opens Settings, activates the `Global Foreground` or `Global Background` swatch row to choose a color in the Visual Color Picker modal, and later clears it via `Backspace` or clicking `( × )`
- **THEN** the Color Picker opens on top of Settings while keeping `[4] Live Preview` updated live, confirming mutates `config.globals.fg`/`bg` as a single undoable edit, and direct clear resets the global color to `None` with undo/redo support

### Requirement: Global cap and default separator Symbol Picker wiring in Settings
The Settings window SHALL open the shared Option A rounded Symbol Picker modal when activating (`Enter`, `Space`, or click) `Default Separator`, global `Start Cap`, or global `End Cap`, while preserving `h`/`l`/`Left`/`Right` preset stepping on `Default Separator` and `Backspace`/`Delete` clearing back to `None`.

#### Scenario: Editing global default separator, start cap, and end cap via Symbol Picker
- **WHEN** a user opens Settings (`,`) and activates `Default Separator`, `Start Cap`, or `End Cap`
- **THEN** the Option A rounded Symbol Picker opens on the `Caps` tab, stages live preview updates in `[4] Live Preview` without mutating `config`, commits accepted edits as a single undoable `HistoryStack` mutation, and clears back to `None` via `Backspace`/`Delete` or `( None )`

### Requirement: Global cap color rows and center_mode stepper in Settings
The Settings window SHALL expose global `Start Cap Color` and `End Cap Color` compact swatch rows opening the shared Visual Color Picker with `( × )` clear parity, and SHALL expose a global `Center Mode` (`Off | Literal | Mirror`) stepper row cycling `config.globals.center_mode` via `h`/`l`, `Left`/`Right`, `+`/`-`, `Enter`/`Space`, or click.

#### Scenario: Configuring global cap colors and Center Mode with undo and live preview
- **WHEN** a user opens Settings (`,`), selects `Start Cap Color` or `End Cap Color` to pick or clear a color, and steps `Center Mode` across `Off`, `Literal`, and `Mirror`
- **THEN** live previews update immediately (including staged picker previews), accepted edits commit as undoable mutations on `HistoryStack`, and `( × )` clears cap colors back to `None` (auto pill-blend / Inherit)

### Requirement: Settings Option A styling, hit-rect alignment, and Nerd Font Off parity
All new Settings cap, cap-color, and `Center Mode` rows SHALL use split-edge form alignment (dimmed `·` leaders when unselected, flush-right controls), right-capped `DarkGray` selected bars with `lift_selected_row_contrast`, zero square-bracket chrome, aligned mouse hit rects, and zero BMP PUA (`U+E000..=U+F8FF`) codepoints when Nerd Font is Off across `160x45`..`40x12`.

#### Scenario: Verifying Settings new rows across responsive viewports and Nerd Font modes
- **WHEN** the Settings modal renders at `(160, 45)`, `(120, 35)`, `(80, 24)`, `(60, 20)`, `(40, 16)`, and `(40, 12)` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** scrolling keeps all rows reachable with exact row and `( × )` clear hit rects, zero square-bracket chrome renders, and `NerdFontMode::Off` emits zero `U+E000..=U+F8FF` codepoints

### Requirement: Element Shape, Capsule Fill, and Cap Join controls in Settings
The Settings window SHALL expose split-edge `Element Shape` (inline `←`/`→` stepper across `builtin_cap_shapes()` plus `Enter`/click opening the Option A Element Shape Picker modal), `Capsule Fill` (`Auto | On | Off`), and `Cap Join` (`Standalone | Chained`) controls above `Start Cap` / `End Cap`, updating `[4] Live Preview` immediately with single-step `HistoryStack` undo/redo while preserving fine-grained cap and `Center Mode` rows underneath.

#### Scenario: Stepping Element Shape, Capsule Fill, and Cap Join inline and opening Shape Picker
- **WHEN** the user opens Settings (`,`), steps `Element Shape`, `Capsule Fill`, and `Cap Join` via keyboard or click, presses `Enter` on `Element Shape`, and runs `Ctrl+Z`
- **THEN** inline stepping mutates `config.globals` as undoable edits updating `[4] Live Preview` immediately, `Enter` opens the Option A rounded Element Shape Picker modal, and all row and stepper hit rects stay aligned across `160x45`..`40x12`
