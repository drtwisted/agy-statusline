## ADDED Requirements

### Requirement: Themes tab Export and Import action controls with Option A rounded chrome
The `Themes` tab action row SHALL expose clickable Option A rounded `Export` (`y` hotkey) and `Import` (`p` hotkey) controls alongside `Apply`, `Revert`, `Reload`, and the `BG` switch, compacting cleanly without overlap or BMP PUA leakage when Nerd Font is Off across `160x45`..`40x12`.

#### Scenario: Triggering Export and Import modals from Themes tab across viewport widths
- **WHEN** the workbench renders the `Themes` tab at `(160, 45)`, `(120, 35)`, `(96, 24)`, `(80, 24)`, `(76, 24)`, `(75, 24)`, `(60, 20)`, `(40, 16)`, and `(40, 12)` under `NerdFontMode::On` and `NerdFontMode::Off`, and the user clicks Export/Import or presses `y`/`p`
- **THEN** all action-row hit rects stay inside the row with zero pairwise overlap, `NerdFontMode::Off` emits zero `U+E000..=U+F8FF` codepoints, and activating Export or Import opens the corresponding Option A rounded modal

### Requirement: Option A rounded Theme Export modal with OSC 52 copy and JSON export
The Theme Export modal SHALL render via `rounded_block`, `split_form_row_line`, and fixed-slot `action_button_slot_spans` (`fixed_slot = true`), exporting either the active configuration or selected catalog preset with a live `agyt1z:` preview, best-effort OSC 52 copy on `( Copy Share )`, and `.json` file export on `( Save .json )`.

#### Scenario: Exporting selected preset or active config via OSC 52 copy and JSON file
- **WHEN** the user opens Theme Export on `Themes`, toggles between `Active Config` and `Selected Preset`, activates `( Copy Share )`, and writes a `.json` file via `( Save .json )`
- **THEN** the modal displays a valid live `agyt1z:` token, queues an OSC 52 (`\x1b]52;c;<std-b64>\x07`) sequence on the isolated terminal output hook with a status toast, writes a valid preset `.json` to disk, and maintains zero horizontal button jitter and PUA-free Nerd Font Off parity

### Requirement: Option A rounded Theme Import modal with collision warning, safety gate, and catalog reload
The Theme Import modal SHALL accept a pasted `agyt1z:` string or `.json` file path, provide an editable `ID` row with inline collision warnings, gate `custom_command` payloads behind a confirmation view defaulting to `( Cancel )`, and offer fixed-slot `( Save to Themes )` and `( Save & Apply )` actions that write `<config-dir>/presets/<id>.json` and reload the catalog immediately.

#### Scenario: Importing a theme string into presets and applying with single-step undo
- **WHEN** the user enters a valid `agyt1z:` share string or `.json` path into Theme Import, inspects or edits `ID` (observing collision warnings if matching an existing user or built-in preset), confirms any `custom_command` safety gate when present, and selects `( Save to Themes )` or `( Save & Apply )`
- **THEN** `<config-dir>/presets/<id>.json` is written atomically, `reload_themes_catalog` adds and highlights the saved preset in `Themes`, and `( Save & Apply )` updates `app.config` as one undoable `HistoryStack` mutation while preserving `_local` metadata
