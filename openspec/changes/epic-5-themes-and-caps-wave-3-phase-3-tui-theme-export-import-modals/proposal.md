# Proposal

## Why

Users customizing status lines inside the interactive workbench TUI need first-class `Export` and `Import` theme workflows directly on the `Themes` tab—supporting both one-click `agyt1z:` share strings (with best-effort OSC 52 clipboard copy and visible preview) and `.json` files, collision warnings, `custom_command` safety confirmation, and immediate catalog reload—built strictly on the Option A Full Rounded + Soft Pills design system.

## What Changes

- Add clickable Option A rounded `Export` (`y` hotkey) and `Import` (`p` hotkey) action buttons to the `Themes` tab action row (`src/tui/themes.rs`), with progressive label compaction and zero overlap alongside `Apply`, `Revert`, `Reload`, and the `BG` switch across `160x45`..`40x12`.
- Add an Option A rounded **Theme Export** modal (`rounded_block`, `split_form_row_line`, fixed-slot `action_button_slot_spans` with `fixed_slot = true`):
  - Toggle export source between `Active Config` (with editable `Kind`, `ID`, `Name`, `Description`, and `Include Title` switch) and `Selected Preset`.
  - Render a live `agyt1z:` share string preview and optional `.json` output path row.
  - Emit best-effort OSC 52 (`\x1b]52;c;<b64>\x07`) via an isolated testable writer hook on `( Copy Share )` (zero OS clipboard crate deps), write portable `.json` on `( Save .json )`, and close on `( Close )`.
- Add an Option A rounded **Theme Import** modal:
  - Single input field accepting either a pasted `agyt1z:` share string or a `.json` file path with live auto-detection and metadata summary.
  - Editable `ID` field with an inline yellow collision warning when `<config-dir>/presets/<id>.json` exists or overrides a built-in preset ID.
  - Mandatory confirmation view (defaulting focus to `( Cancel )`) when `inspect_import_safety` detects `custom_command` entries.
  - Fixed-slot `( Save to Themes )`, `( Save & Apply )`, and `( Cancel )` actions that atomically write `<config-dir>/presets/<id>.json`, run `reload_themes_catalog`, select the imported preset, and (on `Save & Apply`) push one undoable mutation onto `HistoryStack` while preserving `_local`.
- Add comprehensive headless Ratatui `TestBackend` E2E tests across all 9 canonical viewport sizes `(160, 45)`..`(40, 12)` under both `NerdFontMode::On` and `NerdFontMode::Off` verifying zero BMP PUA leakage when Off, hit-rect alignment, OSC 52 payload formatting, collision/safety flows, and single-step undo.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tui-decluttered-chrome-and-theme-browser`: Add Option A rounded `Themes` Export (`y`) and Import (`p`) controls, Theme Export modal (OSC 52 + visible share preview + `.json` export), and Theme Import modal (auto-detect + editable ID + collision/safety guards + Save / Save & Apply + catalog reload).

## Impact

- Parent wave: `openspec/changes/epic-5-themes-and-caps-wave-3-theme-sharing-and-pills/`
- Depends on: `epic-5-themes-and-caps-wave-3-phase-1-theme-share-codec-and-cli`, `epic-5-themes-and-caps-wave-3-phase-2-builtin-pilled-themes-and-snapshots`
- **TUI Design System & Parity Impact:** Must strictly adhere to `openspec/specs/tui-rounded-design-system/spec.md` and `AGENTS.md` (Option A rounded blocks, zero square-bracket chrome, tight pills, `fixed_slot = true` modal buttons, `selected_row_line` with `lift_selected_row_contrast`, `split_form_row_line`, zero BMP PUA under Nerd Font Off, aligned hit rects across `160x45`..`40x12`).
- Target files: `src/tui/themes.rs`, `src/tui/dialogs.rs` (or `src/tui/theme_dialogs.rs`), `src/tui/app.rs`, `src/tui/input.rs`, `src/tui/mod.rs`, and `tests/tui_*.rs`.
