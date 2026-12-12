# Proposal

## Why

Completing the Live Workbench requires first-run onboarding via the Welcome startup window, non-destructive live theme browsing (`F4`), interactive `agy` host hook management (`F7`), portable Import/Export with v2 `custom_command` safety confirmation (`F6`), Safe Config Recovery overwrite confirmation (`F8`), dirty-state quit protection, and a Help overlay.

## What Changes

- **Welcome Startup Window (`src/tui/welcome.rs`):**
  - Shown automatically on startup whenever `_local.workbench.welcome_dismissed` is `false` (no redundant Welcome launcher repeated in main chrome).
  - Displays a concise welcome message, starter preset quick-pick (live-previewed on the bars behind), opt-in experimental drag-and-drop checkbox with explicit terminal-flakiness note, optional `agy` `statusLine`/`title` hook setup toggles, and a `"Don't show again"` checkbox **unchecked by default** (synced with `_local.workbench.welcome_dismissed` and controllable later in the Settings window).
- **`[Themes]` Tab (`F4`, `src/tui/themes.rs`):**
  - Lists built-in and user presets from `PresetCatalog` (surfacing non-fatal `PresetDiagnostic` warnings).
  - Highlighting/hovering a preset stages a non-destructive live preview on the Bottom Status Line & Top Window Title with a `[PREVIEW: <name>]` badge and selectable `PresetApplyScope` (`Full`, `Lines + Title`, `Lines Only`).
  - Leaving `[Themes]` auto-reverts to the working config; clicking `Apply` / pressing `Enter` applies and pushes onto the undo stack.
- **`[Host: agy]` Tab (`F7`, `src/tui/host_tab.rs`):**
  - Integrates Wave 4 `inspect_hooks`, `install_hook`, `uninstall_hook`, `configure_status_line`, and `diagnose_host` to manage `statusLine` and `title` hooks, edit `padding` and `stack_with_default`, handle external-hook force-overwrite confirmation and `--restore-previous`, and display doctor diagnostics/remediation.
- **Modals (`F6`, `F8`, Guards, Help — `src/tui/dialogs.rs`):**
  - **Import/Export modal (`I`/`E`):** Export portable JSON to file; import JSON from file in Replace or RFC 7396 Merge mode with a mandatory confirmation list whenever `ImportSafetyWarning` detects v2 `custom_command` entries.
  - **`F8` Corrupt-Config Save modal:** Mandatory confirmation before saving over a `ConfigStatus::Degraded` file (`[Backup to .corrupt.*.bak & Save]`, `[Export Copy Instead]`, `[Cancel]`).
  - **Dirty-State Quit Guard modal:** `[Save & Quit]`, `[Discard & Quit]`, `[Cancel]`.
  - **Help Overlay (`?`):** Concise reference for click-activate/place/swap mouse controls, vim `hjkl`, `1`–`4` section focus, and global shortcuts.
- **Headless Tests (`tests/tui_welcome_themes_host_dialogs.rs`):**
  - Deterministic `TestBackend` tests covering Welcome startup behavior (unchecked default + suppression once checked), Themes live preview/revert/apply, Host install/uninstall/conflict flows, Import v2 `custom_command` safety guard, `F8` corrupt backup save flow, and dirty quit guard.

## Capabilities

### New Capabilities
- `tui-welcome-themes-host-and-dialogs`: Welcome startup window, non-destructive `[Themes]` live-preview tab, `[Host: agy]` management tab, Import/Export modal with v2 safety confirmation, `F8` recovery modal, dirty quit guard, and `?` Help overlay.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-8-interactive-workbench-tui/`.
- Depends on: `wave-8-phase-3-settings-window-and-workbench-prefs`.
- Consumed by: `wave-8-phase-5-e2e-verification-and-tui-polish`.
