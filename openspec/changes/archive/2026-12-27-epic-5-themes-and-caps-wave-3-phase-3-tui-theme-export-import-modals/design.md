# Design

## Context

See `proposal.md`, parent wave `openspec/changes/epic-5-themes-and-caps-wave-3-theme-sharing-and-pills/design.md` (Decisions D-002, D-003, D-005), and `openspec/specs/tui-rounded-design-system/spec.md` (Option A Full Rounded + Soft Pills). Phase 1 implemented `src/config/theme_share.rs` (`ShareableTheme`, `encode_theme_share_string`, `export_theme_json`, `decode_theme_input`, `validate_theme_id`, `inspect_theme_collision`, `save_theme_preset`), and Phase 2 added the 5 built-in pilled themes (31 total).

## Goals / Non-Goals

**Goals:**
- Expose `Export` (`y`) and `Import` (`p`) directly in the `Themes` tab action row without breaking existing hotkeys (`e`, `i`, `E`, `I`, `a`, `r`, `R`, `f`, `F`, `b`, `h`/`l`/`s`) or overlapping at narrow viewports down to `40x12`.
- Implement Option A rounded `ThemeExportDialog` and `ThemeImportDialog` strictly reusing `src/tui/style.rs` and `src/tui/icons.rs` (`rounded_block`, `split_form_row_line`, `action_button_slot_spans` with `fixed_slot = true`, `selected_row_line`, `lift_selected_row_contrast`, `semantic_switch_spans`, `TuiIcons`).
- Isolate OSC 52 clipboard output behind a testable queue on `WorkbenchApp` (`pending_osc52_payloads` / `take_pending_osc52()` + `format_osc52_clipboard(&str) -> String`) flushed only inside `src/tui/mod.rs::run_workbench`.
- Verify all 9 canonical `TestBackend` sizes `(160, 45)`..`(40, 12)` under both `NerdFontMode::On` and `NerdFontMode::Off` (zero BMP PUA when Off, zero overlapping hit rects, full round-trip + undo tests).

**Non-Goals:**
- Modifying `src/tui/style.rs` or `src/tui/icons.rs` public exports (reusing existing Option A primitives directly).
- Altering the full-config `ImportExportDialog` (`F6`/`E`/`I`).

## Decisions

### 1. Themes Action Row Layout & Progressive Compaction (`src/tui/themes.rs`)
- Add `export_button_rect` and `import_button_rect` to `ThemesState`.
- Action row button set: `Apply`, `Revert`, `Reload`, `Export`, `Import`, plus right-aligned `BG` switch.
- Progressive width tiers so all 5 action pills + `BG` switch stay inside `row.width` with zero pairwise overlap down to `40x12`:
  - Wide: `✓ Apply (Enter)`, `Revert (r)`, `Reload (R)`, `Export (y)`, `Import (p)` + `BG: <switch>`
  - Medium: `✓ Apply`, `Revert`, `Reload`, `Export`, `Import` + `BG: <switch>`
  - Compact: `Apply`, `Rev`, `Rel`, `Exp`, `Imp` + `<switch>` (and ultra-compact `App`, `Rev`, `Rel`, `Exp`, `Imp` + bare switch icon if `< 46` cols).
- Hotkeys on `Themes` (`handle_themes_key`): `y` opens `ThemeExportDialog`, `p` opens `ThemeImportDialog`.

### 2. Option A Rounded `ThemeExportDialog` (`src/tui/theme_dialogs.rs` wired via `src/tui/dialogs.rs`)
- Variants added to `ActiveDialog`: `ThemeExport(Box<ThemeExportDialog>)` and `ThemeImport(Box<ThemeImportDialog>)`.
- Text capture variants added to `TextCapture` (`src/tui/app.rs`):
  - `ThemeExportId`, `ThemeExportName`, `ThemeExportDescription`, `ThemeExportPath`
  - `ThemeImportSource`, `ThemeImportId`
- `ThemeExportDialog` state:
  - `source: ThemeExportSource` (`ActiveConfig` | `SelectedPreset`)
  - `kind: ThemeKind` (editable when `ActiveConfig`, read-only display when `SelectedPreset`)
  - `id: String` (default `"custom-theme"` for `ActiveConfig`, selected preset's ID for `SelectedPreset`)
  - `name: String` (default `"Custom Theme"` / preset name)
  - `description: String` (default `"Exported custom theme."` / preset description)
  - `include_title: bool` (editable switch when `ActiveConfig && kind != Color`)
  - `output_path: String` (optional `.json` file destination; defaults to `<id>.json` placeholder hint)
  - Live-computed `agyt1z:` share string preview box (recomputed from current modal fields; displays validation error inline if ID is invalid)
  - Bottom fixed-slot action buttons (`action_button_slot_spans(..., fixed_slot = true)`): `( Copy Share )`, `( Save .json )`, `( Close )`.
- OSC 52 helper: `encode_osc52_clipboard(text: &str) -> String` builds `format!("\x1b]52;c;{}\x07", encode_standard_base64(text.as_bytes()))`. Clicking/activating `( Copy Share )` validates & encodes the `agyt1z:` string, pushes the OSC 52 sequence to `app.pending_osc52`, and sets `app.status_message = Some("Copied agyt1z: share string via OSC 52 (visible above if terminal blocks clipboard).")`. In `src/tui/mod.rs::run_workbench`, after each `handle_event`, drain `app.take_pending_osc52()` and write+flush to `io::stdout()`.

### 3. Option A Rounded `ThemeImportDialog`
- `ThemeImportDialog` state:
  - `source_input: String` (accepts pasted `agyt1z:...` token OR a filesystem path to `.json` / share file)
  - `decoded: Option<DecodedThemeImport>` (auto-decoded on text commit or explicit decode/save; displays detected kind, name, tags, lines count)
  - `id_input: String` (pre-filled from decoded theme's `id`, editable via `TextCapture::ThemeImportId`)
  - `collision: Option<ThemeCollision>` (recomputed against `app.presets_dir` whenever `id_input` changes; renders inline yellow warning: `"Overwrites existing user preset '<id>.json'"` or `"Overrides built-in preset '<id>'"`)
  - `pending_safety_confirmation: Option<PendingThemeSafetyConfirmation>` (mandatory gate whenever `decoded.safety_warnings` is non-empty; renders warning locations + fixed-slot `( Confirm Import )` / `( Cancel )` defaulting focus to `( Cancel )`!)
  - Bottom fixed-slot action buttons (`fixed_slot = true`): `( Save to Themes )`, `( Save & Apply )`, `( Cancel )`.
- Save & Apply flow:
  1. Resolve target presets dir (`app.presets_dir` or derived from `app.config_path`; error cleanly if unavailable).
  2. Validate `id_input` via `validate_theme_id`, apply `id_input` onto `ShareableTheme`, check safety gate (if unconfirmed `custom_command` warnings exist, enter confirmation screen without touching disk or `app.config`).
  3. Call `save_theme_preset(&presets_dir, &theme, true)` (user already saw inline collision notice inside the modal before clicking Save).
  4. Call `reload_themes_catalog(app)`, select the newly saved preset by `id` (ensuring filter shows it — switch filter to `All` if current filter hides its `ThemeKind`!).
  5. If `Save & Apply`: apply via `apply_preset_preserving_local` and commit via `app.mutate_config(...)` (single undoable mutation on `HistoryStack`), clear staged preview, close modal, and set informative `app.status_message`.

## Risks / Trade-offs

- **Modal height on `40x12` tight terminals → Mitigation:** Compute modal `Rect` clamped to `area` with scrollable form rows or compact layout so buttons and active row remain reachable and zero hit rects overlap even at `40x12`.
- **Bracketed paste vs character-by-character typing for long `agyt1z:` strings → Mitigation:** `TextCapture` handles literal `KeyCode::Char` input AND `Event::Paste(String)` in `src/tui/input.rs` if crossterm emits paste events, appending sanitized single-line text cleanly!
