# Proposal

## Why

Before archiving Wave 8 and completing the `agy-statusline` v1 roadmap, we need end-to-end headless verification proving all workbench screens, interaction models, responsive breakpoints, persistence safeguards, and piped-mode terminal isolation work seamlessly together with zero regressions or warnings.

## What Changes

- **End-to-End Headless Workbench Test Suite (`tests/tui_e2e_workbench.rs`):**
  - Scripted multi-step `ratatui::backend::TestBackend` user journeys:
    1. First launch -> Welcome window (unchecked `"Don't show again"`) -> pick preset -> toggle/dismiss -> reopen Settings (`,`) to verify synced `_local.workbench` prefs and edit `E9` globals.
    2. Section quick focus (`1`–`4`) + vim `hjkl` gallery browse + `/` search -> click-activate gallery widget -> hover & click bottom bar to place -> click-activate bar widget -> hover & click another widget to swap -> click active widget again / `Esc` to deselect -> Inspector option & color edits -> undo/redo -> `Ctrl+S` save & reload verification.
    3. `[Themes]` live preview -> switch tab auto-revert -> return and Apply with `PresetApplyScope` -> `Ctrl+Z` revert.
    4. `[Host: agy]` inspect/install/configure/uninstall against an isolated temp `settings.json`, plus Import modal with v2 `custom_command` safety confirmation and `F8` corrupt-config `.corrupt.<timestamp>.bak` recovery flow.
    5. Responsive viewport matrix (`160x45`, `120x35`, `80x24`, `60x20`, `36x10`) asserting zero panics, readable layout, and narrow-terminal Inspector overlay behavior.
- **Piped-Mode Terminal Isolation & Final Quality Audit:**
  - Verify piped `statusLine` and `--title` paths emit zero raw-mode/alternate-screen/mouse-capture sequences and stay cleanly isolated from `src/tui/`.
  - Polish any remaining edge cases and verify `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and full `cargo test`.

## Capabilities

### New Capabilities
- `tui-e2e-verification`: End-to-end headless workbench journey tests, responsive viewport matrix verification, and piped-mode terminal-isolation audit.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-8-interactive-workbench-tui/`.
- Depends on: `wave-8-phase-4-welcome-themes-host-and-dialogs`.
- Completes: `wave-8-interactive-workbench-tui` (final phase of Wave 8 and the v1 `agy-statusline` architecture).
