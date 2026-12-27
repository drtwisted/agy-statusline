# Tasks

## 1. Themes Action Row, Modal State, and OSC 52 Clipboard Hook

- [x] 1.1 Extend `ThemesState`, `ActiveDialog`, `TextCapture`, and `WorkbenchApp` (`pending_osc52` + `take_pending_osc52`) in `src/tui/app.rs`, drain pending OSC 52 sequences in `src/tui/mod.rs::run_workbench`, and add clickable Option A rounded `Export` (`y`) and `Import` (`p`) action controls with progressive width compaction to `src/tui/themes.rs`; verify with `cargo test --lib tui::themes`.

## 2. Option A Rounded Theme Export and Import Modals

- [x] 2.1 Implement Option A rounded `ThemeExportDialog` and `ThemeImportDialog` (new `src/tui/theme_dialogs.rs` wired through `src/tui/dialogs.rs`, `src/tui/input.rs`, and `src/tui/mod.rs`) reusing `rounded_block`, `split_form_row_line`, `action_button_slot_spans` (`fixed_slot = true`), `selected_row_line`, `semantic_switch_spans`, and `TuiIcons`: Export supports `Active Config` / `Selected Preset`, live `agyt1z:` preview, OSC 52 `( Copy Share )`, and `( Save .json )`; Import supports auto-detecting `agyt1z:` or `.json` path (including `Event::Paste`), editable `ID` with inline collision warnings, mandatory `custom_command` safety confirmation defaulting to `( Cancel )`, and `( Save to Themes )` / `( Save & Apply )` with immediate `reload_themes_catalog` and single-step undo preserving `_local`; verify with `cargo test --lib tui::`.

## 3. Headless `TestBackend` Matrix and E2E Verification

- [x] 3.1 Add comprehensive headless `TestBackend` integration tests in `tests/tui_theme_sharing.rs` (and update any affected `tests/tui_*.rs` checks) covering all 9 canonical sizes `(160, 45)`, `(120, 35)`, `(96, 24)`, `(80, 24)`, `(76, 24)`, `(75, 24)`, `(60, 20)`, `(40, 16)`, `(40, 12)` under both `NerdFontMode::On` and `NerdFontMode::Off`: zero BMP PUA (`U+E000..=U+F8FF`) when Off, zero overlapping hit rects on `Themes` action row and both modals, OSC 52 sequence verification, `.json` + `agyt1z:` round-trip export/import, collision warning, `custom_command` cancel-default safety gate, immediate catalog reload, and `Save & Apply` single-step undo/redo; verify `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate epic-5-themes-and-caps-wave-3-phase-3-tui-theme-export-import-modals --strict` pass cleanly.
