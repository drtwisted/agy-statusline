# tui-welcome-themes-host-and-dialogs Specification

## Purpose

Defines the Welcome startup window, non-destructive `[Themes]` live-preview tab, `[Host: agy]` management tab, Import/Export modal with v2 `custom_command` safety confirmation, `F8` corrupt-config overwrite modal, dirty-state quit guard, and `?` Help overlay for the `agy-statusline` Live Workbench TUI.

## Requirements

### Requirement: Welcome startup window with upfront setup options and unchecked default dismiss box
The workbench SHALL open a Welcome startup window automatically whenever `_local.workbench.welcome_dismissed` is `false` and the loaded configuration is not in `ConfigStatus::Degraded`, presenting a concise welcome message, starter Layout and Color preset quick-picks with live preview behind, `Nerd Font` (`Auto | On | Off`) selector, opt-in experimental drag-and-drop checkbox with terminal-flakiness note, optional `agy` hook setup toggles, and an unchecked `"Don't show again"` checkbox.

#### Scenario: First-run startup opens Welcome with unchecked dismiss box and no chrome launcher
- **WHEN** the workbench starts with default or non-dismissed `_local.workbench` preferences in a non-degraded state
- **THEN** the Welcome window opens automatically with `"Don't show again"` unchecked, displays the welcome message, starter preset quick-picks, `Nerd Font` selector, drag-and-drop caveat note, and `agy` hook setup toggles, and main chrome contains no redundant Welcome launcher

#### Scenario: Checking Don't show again persists suppression across relaunches until re-enabled in Settings
- **WHEN** the user checks `"Don't show again"` in the Welcome window and dismisses it, then relaunches the workbench from the same config path
- **THEN** `_local.workbench.welcome_dismissed` is saved as `true` and the relaunched workbench opens directly without the Welcome window until the user unchecks the preference in Settings

#### Scenario: Starter preset quick-pick in Welcome live-previews behind and commits on dismissal
- **WHEN** the user selects starter layout or color presets inside the Welcome window and confirms entry into the workbench
- **THEN** the `[4] Live Preview` dock behind the Welcome window previews those selections live while open, and confirming entry applies the chosen configuration as an undoable working config edit while preserving `_local.workbench`

### Requirement: Themes tab with non-destructive live preview, scope selection, and undoable Apply
The `[Themes]` tab (accessible via tab navigation, mouse click, or `F4`) SHALL list built-in and user presets from `PresetCatalog` with clickable `All | Layout | Color | Compound` kind filter tabs (`f`/`F`), inline 5-dot color swatches on palette-bearing themes, live `Theme BG` toggle (`b` or click), non-fatal `PresetDiagnostic` warnings, non-destructive live preview with `[PREVIEW: <name>]` badge and selectable apply scope (`h`/`l`/`s`), auto-revert on leave, and undoable `Apply`.

#### Scenario: Highlighting or hovering a theme previews without mutating working config and auto-reverts on leave
- **WHEN** the user opens `[Themes]`, optionally filters by `ThemeKind`, highlights or hovers a preset to preview it, and switches to another tab without pressing `Apply`
- **THEN** `[4] Live Preview` displays the staged preset alongside a `[PREVIEW: <name>]` indicator during browsing, `app.config` and dirty state remain untouched, and leaving `[Themes]` immediately restores the working configuration preview

#### Scenario: Selecting apply scope and pressing Apply commits an undoable preset update
- **WHEN** the user selects an apply scope in `[Themes]` (or uses kind-aware defaults on a `Color` preset) and activates `Apply` (via `Enter` or click)
- **THEN** the preset is applied via `apply_preset` onto the working config while preserving `_local.workbench`, any `PresetNotice` is surfaced, the `[PREVIEW: ...]` badge clears, and `Ctrl+Z` restores the prior configuration

#### Scenario: Malformed user presets surface non-fatal PresetDiagnostic warnings
- **WHEN** `<config-dir>/presets/` contains a malformed `.json` file alongside valid built-in or user presets
- **THEN** `[Themes]` renders all valid presets normally and displays the non-fatal `PresetDiagnostic` warning without crashing

### Requirement: Host management tab wired to Wave 4 hook lifecycle and diagnostics
The `[Host: agy]` tab (accessible via tab navigation, mouse click, or `F7`) SHALL inspect and manage Antigravity CLI `statusLine` and `title` hooks using Wave 4 `inspect_hooks`, `install_hook`, `uninstall_hook`, `configure_status_line`, and `diagnose_host`, including `padding` and `stack_with_default` controls, external-hook force-overwrite confirmation, restore-previous uninstall, and doctor diagnostics with remediation.

#### Scenario: Installing, configuring, and uninstalling hooks updates host settings.json cleanly
- **WHEN** the user installs `statusLine` and `title` hooks in `[Host: agy]`, adjusts `padding` and toggles `stack_with_default`, and later uninstalls them
- **THEN** the host `settings.json` file is updated atomically via Wave 4 APIs and the displayed hook status and doctor diagnostics refresh immediately

#### Scenario: External hook conflict requires explicit force-overwrite confirmation and supports restore-previous
- **WHEN** host `settings.json` contains a third-party `statusLine` or `title` command and the user triggers Install in `[Host: agy]`
- **THEN** the tab prompts for explicit force-overwrite confirmation without mutating disk first; confirming installs with `force: true` and saves the displaced snapshot to the sidecar, and subsequently selecting Uninstall & Restore Previous restores the original external hook

### Requirement: Import and Export modal with mandatory v2 custom_command safety confirmation
The workbench SHALL provide an Import/Export modal (opened via `F6`, `I`, or `E`) supporting portable JSON file export via `export_portable` and file import via `import_config` in `Replace` or RFC 7396 `Merge` mode, refusing to apply any import with `ImportSafetyWarning` entries until the user reviews every warning and explicitly confirms.

#### Scenario: Portable export writes schemaVersion 1 JSON without local workbench metadata
- **WHEN** the user opens the Export modal (`E`), enters a destination path, and confirms export
- **THEN** a portable JSON file is written containing `schemaVersion: 1` and omitting `_local` metadata

#### Scenario: Importing a payload with v2 custom_command requires explicit safety confirmation
- **WHEN** the user opens the Import modal (`I`), selects `Replace` or `Merge`, enters a path to a JSON file containing a `custom_command` widget or top-level `custom_commands` entry, and runs Import
- **THEN** the working config is NOT mutated yet and the modal lists every `ImportSafetyWarning` location and command preview; cancelling leaves the working config unchanged, whereas explicitly confirming applies the imported config onto the undo stack

### Requirement: Safe save flow and mandatory F8 corrupt-config overwrite confirmation modal
Pressing `Ctrl+S` SHALL save a non-degraded configuration via `save_config` and mark the workbench clean, whereas attempting to save while `ConfigStatus::Degraded` (or pressing `F8` / clicking the `F8` banner) SHALL open a mandatory confirmation modal offering `[Backup to .corrupt.*.bak & Save]`, `[Export Copy Instead]`, and `[Cancel]` before ever passing `allow_overwrite_corrupt: true`.

#### Scenario: Saving over a degraded config requires explicit backup-and-overwrite confirmation
- **WHEN** the workbench loaded a malformed `settings.json` in `ConfigStatus::Degraded` mode and the user presses `Ctrl+S` or `F8`
- **THEN** the `F8` overwrite confirmation modal opens without modifying the corrupt file on disk; selecting `[Cancel]` keeps the corrupt file untouched and the `F8` banner visible, `[Export Copy Instead]` opens the Export modal, and `[Backup to .corrupt.*.bak & Save]` writes the `.corrupt.<timestamp>.bak` backup and saves cleanly

### Requirement: Dirty-state quit guard modal and Help overlay
Pressing `q` while unsaved changes exist SHALL open a dirty-state quit guard modal offering `[Save & Quit]`, `[Discard & Quit]`, and `[Cancel]` (chaining into the `F8` modal if degraded), while pressing `?` SHALL open a dismissible Help overlay documenting click-activate/place/swap mouse controls, vim `hjkl` navigation, `1`–`4` section focus, and global shortcuts.

#### Scenario: Quitting with unsaved changes prompts Save, Discard, or Cancel
- **WHEN** the user has unsaved edits (`is_dirty() == true`) and presses `q`
- **THEN** the workbench stays open and shows the Quit Guard modal; `[Cancel]` or `Esc` returns to editing, `[Discard & Quit]` exits without writing disk, and `[Save & Quit]` saves via the safe save flow before exiting

#### Scenario: Help overlay opens with question mark and documents mouse and keyboard controls
- **WHEN** the user presses `?` outside of text input capture
- **THEN** the Help overlay opens listing click-activate/hover-place/swap mouse controls, vim `hjkl`, `1`–`4` section focus, and global shortcuts, and closes cleanly on `?`, `Esc`, or `[Close]`

### Requirement: Rounded frames, soft pills, and semantic switches across Welcome, Themes, Host, and Dialogs
The `Welcome` modal, `[Themes]` browser, `[Host: agy]` tab, and modal `Dialogs` SHALL render all borders with `BorderType::Rounded`, render filter tabs, scope chips, and action buttons as soft pills, render Host badges with rounded glyphs, and render all binary toggles as color-coded semantic switches.

#### Scenario: Rendering Welcome, Themes, Host, and modal Dialogs in the rounded design language
- **WHEN** the user navigates through `Welcome`, `[Themes]`, `[Host: agy]`, `?` Help, `F6` Transfer, `F8` Recovery, Host Force Overwrite, and Quit Guard overlays across supported viewports
- **THEN** every container uses `BorderType::Rounded` (`╭─╮╰─╯`), every filter/scope/action/close control renders as a clickable soft pill with aligned mouse hit rects, Host status badges display `● OK` / `▲ WARN` / `× ERR` (or 1-cell Nerd Font equivalents), and every binary setting renders as a color-coded semantic switch
