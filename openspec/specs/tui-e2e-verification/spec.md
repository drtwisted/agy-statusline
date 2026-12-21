# tui-e2e-verification Specification

## Purpose

Defines end-to-end headless `TestBackend` verification journeys across all Live Workbench TUI screens, interaction models, responsive breakpoints, persistence safeguards, and piped-mode terminal isolation guarantees for `agy-statusline`.

## Requirements

### Requirement: End-to-end onboarding, Settings, and portable persistence journey
The end-to-end headless test suite SHALL verify a continuous multi-step user journey from first launch through the Welcome startup window (unchecked `"Don't show again"`, starter preset quick-pick, dismissal) into the dedicated Settings window (`,` verifying synced `_local.workbench` preferences and editing `E9` globals), saving via `Ctrl+S`, relaunching to confirm persisted state, and verifying portable export strips `_local`.

#### Scenario: First launch Welcome onboarding flows seamlessly into Settings, save, and relaunch
- **WHEN** a headless test launches `WorkbenchApp::from_env` against an isolated temp config path, picks a starter preset and checks `"Don't show again"` in Welcome, dismisses into the workbench, opens Settings via `,` to inspect `_local.workbench` and update `E9` globals, saves with `Ctrl+S`, and relaunches
- **THEN** the starter preset, `E9` global styling, and `_local.workbench.welcome_dismissed = true` persist across relaunch (skipping Welcome), while `export_portable` omits `_local`

### Requirement: End-to-end navigation, click-activate/place/swap, Inspector, undo/redo, and save journey
The end-to-end headless test suite SHALL verify section quick focus (`1`–`4`), vim `hjkl` gallery browsing and `/` search, click-activate gallery placement onto the bottom bar, click-activate bar-widget hover swap, deselect via re-click and `Esc`, Inspector option and color edits, `Ctrl+Z`/`Ctrl+Y` undo/redo, and `Ctrl+S` save with disk reload fidelity.

#### Scenario: Keyboard and mouse editing journey persists faithfully across save and reload
- **WHEN** a headless test focuses sections via `1`–`4`, searches with `/`, navigates with `hjkl`, click-activates a gallery widget and clicks a bottom-bar slot to place it, swaps two bar widgets via click-hover-click, tests deselect via second click and `Esc`, edits widget options and colors in the Inspector, exercises `Ctrl+Z`/`Ctrl+Y`, and presses `Ctrl+S`
- **THEN** every intermediate live preview and undo/redo state matches expectations and reloading the saved `settings.json` reproduces the final configuration exactly

### Requirement: End-to-end Themes, Host lifecycle, Import safety, and F8 recovery journeys
The end-to-end headless test suite SHALL verify `[Themes]` live preview, tab-leave auto-revert, scoped Apply, and `Ctrl+Z` revert; `[Host: agy]` inspect, install, configure, and uninstall against an isolated temp `settings.json`; Import modal v2 `custom_command` safety confirmation; and `F8` corrupt-config `.corrupt.<timestamp>.bak` recovery.

#### Scenario: Themes non-destructive preview, Host lifecycle, Import v2 guard, and F8 recovery pass end to end
- **WHEN** headless journeys exercise `[Themes]` preview/auto-revert/apply/undo, `[Host: agy]` install/configure/uninstall on a temp host `settings.json`, importing a v2 `custom_command` JSON payload through the Import modal, and saving over a malformed config through the `F8` confirmation modal
- **THEN** unapplied theme previews never mutate config, host `settings.json` reflects every hook mutation cleanly, v2 `custom_command` imports block until explicitly confirmed, and `F8` recovery preserves the original corrupt bytes in a sibling `.corrupt.<timestamp>.bak` file before writing a valid config

### Requirement: Responsive viewport matrix across screens and modals
The end-to-end headless test suite SHALL render all workbench screens and modals across the canonical viewports (`160x45`, `120x35`, `80x24`, `60x20`, `40x12`, and `36x10`) asserting zero panics, non-overlapping layout rectangles for the 1-row `[1]` header and consolidated `[4] Live Preview` dock, readable content, minimum-size resize guard at `36x10`, and `80x24` overlay Inspector toggle/dismissal keeping `[1]` and `[4]` visible.

#### Scenario: All screens and modals render cleanly across all five breakpoints
- **WHEN** a headless test renders Status Line, Window Title, Themes (including kind filters and swatches), Host, Welcome, Settings, Import/Export, `F8` Corrupt Overwrite, Quit Guard, and Help views at `160x45`, `120x35`, `80x24`, `60x20`, `40x12`, and `36x10`
- **THEN** every frame renders without panics or overlapping chrome rects, `80x24` keeps `[1]` and `[4] Live Preview` visible while opening and dismissing the overlay Inspector, and `36x10` displays the minimum-size resize guard

### Requirement: Piped-mode terminal isolation and strict TUI module boundary
Piped `statusLine` and `--title` execution paths SHALL emit zero TUI terminal-control sequences (alternate screen, mouse capture, raw-mode/cursor-hide escapes) on stdout or stderr, and all `ratatui` and `crossterm` source imports under `src/` SHALL remain strictly confined inside `src/tui/`.

#### Scenario: Piped statusLine and title invocations emit no TUI terminal escape sequences
- **WHEN** the compiled `agy-statusline` binary executes in piped `statusLine` mode and piped `--title` mode with synthetic stdin JSON
- **THEN** stdout and stderr contain zero alternate-screen (`\x1b[?1049`), mouse-capture (`\x1b[?1000`, `\x1b[?1002`, `\x1b[?1003`, `\x1b[?1006`), or cursor-hide (`\x1b[?25l`) sequences

#### Scenario: Source tree enforces TUI crate isolation inside src/tui/
- **WHEN** the test suite inspects all `.rs` source files under `src/` outside `src/tui/`
- **THEN** no non-TUI module imports or references `ratatui` or `crossterm`
