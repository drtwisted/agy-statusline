# Spec Delta

## MODIFIED Requirements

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
