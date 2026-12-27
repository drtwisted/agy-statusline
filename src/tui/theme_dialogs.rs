//! Option A rounded Theme Export and Theme Import modal dialogs (`y` / `p` on `[Themes]`).
//!
//! Strictly reuses [`crate::tui::style`] and [`crate::tui::icons::TuiIcons`] primitives
//! (`rounded_block`, `split_form_row_line`, `action_button_slot_spans` with `fixed_slot = true`,
//! `selected_row_line`, `semantic_switch_spans`, `soft_pill_spans_on_bg`, `action_pill_span`,
//! `stepper_text`) with zero square-bracket chrome and PUA-free Nerd Font Off parity.

use std::fs;
use std::path::{Path, PathBuf};

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

use crate::config::{
    DEFAULT_EXPORT_THEME_DESCRIPTION, DEFAULT_EXPORT_THEME_ID, DEFAULT_EXPORT_THEME_NAME,
    DecodedTheme, ShareableTheme, THEME_SHARE_PREFIX, ThemeCollision, ThemeExportOptions,
    ThemeInputFormat, ThemeKind, builtin_presets, decode_theme, encode_theme_share,
    export_theme_json, inspect_theme_collision, presets_dir_for_config, save_theme_preset,
    validate_theme_id,
};
use crate::render::{display_width_plain, truncate_to_width};
use crate::tui::app::{ActiveDialog, TextCapture, ThemeFilterKind, WorkbenchApp};
use crate::tui::icons::TuiIcons;
use crate::tui::interaction::rect_contains;
use crate::tui::style::{
    action_button_slot_spans, action_pill_span, rounded_block, selected_action_pill_spans,
    selected_row_line, semantic_switch_spans, soft_pill_spans_on_bg, soft_pill_width,
    split_form_row_line, stepper_text,
};
use crate::tui::themes::{
    apply_preset_preserving_local, ensure_theme_visible, reload_themes_catalog, stage_theme_preview,
};

const STANDARD_BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encodes `input` using standard RFC 4648 base64 with `=` padding (used for OSC 52 payloads).
#[must_use]
pub fn encode_standard_base64(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let (chunks, rem) = input.as_chunks::<3>();
    for chunk in chunks {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(chunk[1]) << 8) | u32::from(chunk[2]);
        out.push(STANDARD_BASE64_ALPHABET[((n >> 18) & 0x3f) as usize] as char);
        out.push(STANDARD_BASE64_ALPHABET[((n >> 12) & 0x3f) as usize] as char);
        out.push(STANDARD_BASE64_ALPHABET[((n >> 6) & 0x3f) as usize] as char);
        out.push(STANDARD_BASE64_ALPHABET[(n & 0x3f) as usize] as char);
    }
    match rem.len() {
        1 => {
            let n = u32::from(rem[0]) << 16;
            out.push(STANDARD_BASE64_ALPHABET[((n >> 18) & 0x3f) as usize] as char);
            out.push(STANDARD_BASE64_ALPHABET[((n >> 12) & 0x3f) as usize] as char);
            out.push('=');
            out.push('=');
        }
        2 => {
            let n = (u32::from(rem[0]) << 16) | (u32::from(rem[1]) << 8);
            out.push(STANDARD_BASE64_ALPHABET[((n >> 18) & 0x3f) as usize] as char);
            out.push(STANDARD_BASE64_ALPHABET[((n >> 12) & 0x3f) as usize] as char);
            out.push(STANDARD_BASE64_ALPHABET[((n >> 6) & 0x3f) as usize] as char);
            out.push('=');
        }
        _ => {}
    }
    out
}

/// Formats a best-effort OSC 52 clipboard write sequence (`\x1b]52;c;<std-base64>\x07`).
#[must_use]
pub fn encode_osc52_clipboard(text: &str) -> String {
    format!("\x1b]52;c;{}\x07", encode_standard_base64(text.as_bytes()))
}

/// Export source selector inside [`ThemeExportDialog`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeExportSource {
    /// Export the current working `app.config` with editable metadata fields.
    #[default]
    ActiveConfig,
    /// Export the currently selected catalog preset from `[Themes]`.
    SelectedPreset,
}

/// State for the Option A rounded Theme Export modal (`y` on `[Themes]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeExportDialog {
    /// Whether exporting `ActiveConfig` or `SelectedPreset`.
    pub source: ThemeExportSource,
    /// Theme kind when exporting `ActiveConfig` (or selected preset's kind).
    pub kind: ThemeKind,
    /// Theme ID (editable for `ActiveConfig`).
    pub id: String,
    /// Theme display name (editable for `ActiveConfig`).
    pub name: String,
    /// Theme short description (editable for `ActiveConfig`).
    pub description: String,
    /// Whether to include `config.title` when `ActiveConfig && kind != Color`.
    pub include_title: bool,
    /// Optional `.json` output path (defaults to `<id>.json` when blank).
    pub output_path: String,
    /// Focused row (`0..=6` form rows, `7` bottom action button row).
    pub selected_row: usize,
    /// Focused bottom button (`0` = Copy Share, `1` = Save .json, `2` = Close).
    pub selected_action: usize,
    /// Vertical scroll offset for form rows on tight viewports.
    pub scroll_offset: usize,
    /// Last validation or I/O error surfaced inline.
    pub error: Option<String>,
    /// Outer bounding rectangle of the modal.
    pub window_rect: Rect,
    /// Hit rectangle for the header `( × Close )` button.
    pub close_button_rect: Rect,
    /// Hit rectangles for visible form rows `(row_index, Rect)`.
    pub row_rects: Vec<(usize, Rect)>,
    /// Hit rectangles for `( Copy Share )`, `( Save .json )`, and `( Close )`.
    pub action_rects: [Rect; 3],
}

impl Default for ThemeExportDialog {
    fn default() -> Self {
        Self {
            source: ThemeExportSource::ActiveConfig,
            kind: ThemeKind::Compound,
            id: DEFAULT_EXPORT_THEME_ID.to_owned(),
            name: DEFAULT_EXPORT_THEME_NAME.to_owned(),
            description: DEFAULT_EXPORT_THEME_DESCRIPTION.to_owned(),
            include_title: false,
            output_path: String::new(),
            selected_row: 0,
            selected_action: 0,
            scroll_offset: 0,
            error: None,
            window_rect: Rect::default(),
            close_button_rect: Rect::default(),
            row_rects: Vec::new(),
            action_rects: [Rect::default(); 3],
        }
    }
}

/// Pending `custom_command` safety confirmation inside [`ThemeImportDialog`].
#[derive(Debug, Clone, PartialEq)]
pub struct PendingThemeSafetyConfirmation {
    /// Decoded theme awaiting explicit confirmation before disk write / apply.
    pub decoded: DecodedTheme,
    /// Validated target preset ID chosen by the user.
    pub target_id: String,
    /// `true` for `( Save & Apply )`, `false` for `( Save to Themes )`.
    pub apply_after_save: bool,
    /// Vertical scroll offset for the warning list.
    pub warning_scroll: usize,
    /// Focused confirmation button (`0` = Confirm Import, `1` = Cancel; defaults to `1`).
    pub selected_action: usize,
}

/// State for the Option A rounded Theme Import modal (`p` on `[Themes]`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ThemeImportDialog {
    /// Single input field accepting either an `agyt1z:` share string or a `.json` file path.
    pub source_input: String,
    /// Auto-decoded theme summary when `source_input` is valid.
    pub decoded: Option<DecodedTheme>,
    /// Editable target preset ID (pre-filled from decoded theme).
    pub id_input: String,
    /// Inline collision inspection result against `<presets_dir>/<id>.json` and built-ins.
    pub collision: Option<ThemeCollision>,
    /// Mandatory confirmation prompt when `decoded.safety_warnings` is non-empty.
    pub pending_safety_confirmation: Option<PendingThemeSafetyConfirmation>,
    /// Last decode, validation, or I/O error surfaced inline.
    pub error: Option<String>,
    /// Focused row (`0` = Source input, `1` = ID input, `2` = bottom button row).
    pub selected_row: usize,
    /// Focused bottom button (`0` = Save to Themes, `1` = Save & Apply, `2` = Cancel).
    pub selected_action: usize,
    /// Outer bounding rectangle of the modal.
    pub window_rect: Rect,
    /// Hit rectangle for the header `( × Close )` button.
    pub close_button_rect: Rect,
    /// Hit rectangles for form rows `(row_index, Rect)`.
    pub row_rects: Vec<(usize, Rect)>,
    /// Hit rectangles for `( Save to Themes )`, `( Save & Apply )`, and `( Cancel )`.
    pub action_rects: [Rect; 3],
    /// Hit rectangle for `( Confirm Import )` during safety confirmation.
    pub confirm_button_rect: Rect,
    /// Hit rectangle for `( Cancel )` during safety confirmation.
    pub cancel_button_rect: Rect,
}

/// Opens the Option A rounded Theme Export modal (`y` on `[Themes]`).
pub fn open_theme_export_dialog(app: &mut WorkbenchApp) {
    if app.is_text_input_active() {
        app.cancel_text_capture();
    }
    app.dialogs.active = ActiveDialog::ThemeExport(Box::default());
}

/// Opens the Option A rounded Theme Import modal (`p` on `[Themes]`).
pub fn open_theme_import_dialog(app: &mut WorkbenchApp) {
    if app.is_text_input_active() {
        app.cancel_text_capture();
    }
    app.dialogs.active = ActiveDialog::ThemeImport(Box::default());
}

fn cycle_theme_kind(kind: ThemeKind, delta: isize) -> ThemeKind {
    match (kind, delta >= 0) {
        (ThemeKind::Compound, true) => ThemeKind::Layout,
        (ThemeKind::Layout, true) => ThemeKind::Color,
        (ThemeKind::Color, true) => ThemeKind::Compound,
        (ThemeKind::Compound, false) => ThemeKind::Color,
        (ThemeKind::Color, false) => ThemeKind::Layout,
        (ThemeKind::Layout, false) => ThemeKind::Compound,
    }
}

fn theme_kind_name(kind: ThemeKind) -> &'static str {
    match kind {
        ThemeKind::Compound => "Compound",
        ThemeKind::Layout => "Layout",
        ThemeKind::Color => "Color",
    }
}

fn build_export_theme(
    app: &WorkbenchApp,
    dlg: &ThemeExportDialog,
) -> Result<ShareableTheme, String> {
    match dlg.source {
        ThemeExportSource::SelectedPreset => {
            let preset = app
                .themes
                .catalog
                .presets
                .get(app.themes.selected_preset)
                .ok_or_else(|| "No preset is currently selected.".to_owned())?;
            Ok(ShareableTheme::from_preset(preset))
        }
        ThemeExportSource::ActiveConfig => {
            let id = dlg.id.trim();
            validate_theme_id(id).map_err(|err| err.to_string())?;
            let opts = ThemeExportOptions {
                id: Some(id.to_owned()),
                name: Some(dlg.name.clone()),
                description: Some(dlg.description.clone()),
                tags: Vec::new(),
                kind: dlg.kind,
                include_title: dlg.include_title && dlg.kind != ThemeKind::Color,
            };
            Ok(ShareableTheme::from_config(&app.config, &opts))
        }
    }
}

fn sync_export_source_fields(app: &WorkbenchApp, dlg: &mut ThemeExportDialog) {
    dlg.error = None;
    match dlg.source {
        ThemeExportSource::SelectedPreset => {
            if let Some(preset) = app.themes.catalog.presets.get(app.themes.selected_preset) {
                dlg.kind = preset.kind;
                dlg.id = preset.id.clone();
                dlg.name = preset.name.clone();
                dlg.description = preset.description.clone();
                dlg.include_title = preset.title.is_some();
            }
        }
        ThemeExportSource::ActiveConfig => {
            dlg.kind = ThemeKind::Compound;
            dlg.id = DEFAULT_EXPORT_THEME_ID.to_owned();
            dlg.name = DEFAULT_EXPORT_THEME_NAME.to_owned();
            dlg.description = DEFAULT_EXPORT_THEME_DESCRIPTION.to_owned();
            dlg.include_title = false;
        }
    }
}

/// Commits active text capture for any Theme Export or Theme Import modal field.
pub fn commit_theme_dialog_text_capture(app: &mut WorkbenchApp) {
    let capture = std::mem::take(&mut app.text_capture);
    let buffer = std::mem::take(&mut app.text_buffer);
    let presets_dir = resolved_presets_dir(app);

    match capture {
        TextCapture::ThemeExportId => {
            if let ActiveDialog::ThemeExport(ref mut dlg) = app.dialogs.active {
                dlg.id = buffer.trim().to_owned();
                dlg.error = None;
            }
        }
        TextCapture::ThemeExportName => {
            if let ActiveDialog::ThemeExport(ref mut dlg) = app.dialogs.active {
                dlg.name = buffer;
                dlg.error = None;
            }
        }
        TextCapture::ThemeExportDescription => {
            if let ActiveDialog::ThemeExport(ref mut dlg) = app.dialogs.active {
                dlg.description = buffer;
                dlg.error = None;
            }
        }
        TextCapture::ThemeExportPath => {
            if let ActiveDialog::ThemeExport(ref mut dlg) = app.dialogs.active {
                dlg.output_path = buffer.trim().to_owned();
                dlg.error = None;
                dlg.selected_row = 7;
                dlg.selected_action = 1; // Focus Save .json
            }
        }
        TextCapture::ThemeImportSource => {
            if let ActiveDialog::ThemeImport(ref mut dlg) = app.dialogs.active {
                dlg.source_input = buffer.trim().to_owned();
                refresh_import_decode(dlg, presets_dir.as_deref());
                if dlg.decoded.is_some() {
                    dlg.selected_row = 1; // Advance to editable ID row
                }
            }
        }
        TextCapture::ThemeImportId => {
            if let ActiveDialog::ThemeImport(ref mut dlg) = app.dialogs.active {
                dlg.id_input = buffer.trim().to_owned();
                dlg.error = None;
                refresh_import_collision(dlg, presets_dir.as_deref());
                dlg.selected_row = 2; // Advance to bottom action buttons
            }
        }
        _ => {}
    }
}

/// Handles pasted text when [`ThemeImportDialog`] is open without active text capture.
pub fn handle_theme_import_direct_paste(app: &mut WorkbenchApp, clean_text: &str) -> bool {
    let presets_dir = resolved_presets_dir(app);
    if let ActiveDialog::ThemeImport(ref mut dlg) = app.dialogs.active
        && dlg.pending_safety_confirmation.is_none()
    {
        dlg.source_input = clean_text.trim().to_owned();
        refresh_import_decode(dlg, presets_dir.as_deref());
        if dlg.decoded.is_some() {
            dlg.selected_row = 1;
        }
        return true;
    }
    false
}

fn resolved_presets_dir(app: &WorkbenchApp) -> Option<PathBuf> {
    app.presets_dir
        .clone()
        .or_else(|| app.config_path.as_deref().map(presets_dir_for_config))
}

fn decode_source_input(raw: &str) -> Result<DecodedTheme, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Enter an agyt1z: share string or .json file path.".to_owned());
    }
    if trimmed.starts_with(THEME_SHARE_PREFIX) || trimmed.starts_with('{') {
        decode_theme(trimmed).map_err(|err| err.to_string())
    } else {
        let path = PathBuf::from(trimmed);
        let contents = fs::read_to_string(&path)
            .map_err(|err| format!("Failed to read {}: {err}", path.display()))?;
        decode_theme(&contents).map_err(|err| err.to_string())
    }
}

fn refresh_import_decode(dlg: &mut ThemeImportDialog, presets_dir: Option<&Path>) {
    let trimmed = dlg.source_input.trim();
    if trimmed.is_empty() {
        dlg.decoded = None;
        dlg.collision = None;
        dlg.error = None;
        return;
    }
    match decode_source_input(trimmed) {
        Ok(decoded) => {
            dlg.id_input = decoded.theme.id.clone();
            dlg.decoded = Some(decoded);
            dlg.error = None;
            refresh_import_collision(dlg, presets_dir);
        }
        Err(err) => {
            dlg.decoded = None;
            dlg.collision = None;
            dlg.error = Some(err);
        }
    }
}

fn refresh_import_collision(dlg: &mut ThemeImportDialog, presets_dir: Option<&Path>) {
    let id = dlg.id_input.trim();
    if validate_theme_id(id).is_err() {
        dlg.collision = None;
        return;
    }
    if let Some(dir) = presets_dir {
        dlg.collision = inspect_theme_collision(dir, id).ok();
    } else {
        let overrides_builtin = builtin_presets().iter().any(|p| p.id == id);
        dlg.collision = Some(ThemeCollision {
            id: id.to_owned(),
            target_path: PathBuf::from(format!("{id}.json")),
            user_file_exists: false,
            overrides_builtin,
        });
    }
}

fn execute_theme_export_copy(app: &mut WorkbenchApp) -> bool {
    let ActiveDialog::ThemeExport(mut dlg) = std::mem::take(&mut app.dialogs.active) else {
        return false;
    };
    let res = build_export_theme(app, &dlg)
        .and_then(|theme| encode_theme_share(&theme).map_err(|err| err.to_string()));
    match res {
        Ok(token) => {
            app.queue_osc52(encode_osc52_clipboard(&token));
            dlg.error = None;
            app.status_message = Some(
                "Copied agyt1z: share string via OSC 52 (visible above if terminal blocks clipboard)."
                    .to_owned(),
            );
            app.dialogs.active = ActiveDialog::ThemeExport(dlg);
            true
        }
        Err(err) => {
            dlg.error = Some(err);
            app.dialogs.active = ActiveDialog::ThemeExport(dlg);
            false
        }
    }
}

fn execute_theme_export_save_json(app: &mut WorkbenchApp) -> bool {
    let ActiveDialog::ThemeExport(mut dlg) = std::mem::take(&mut app.dialogs.active) else {
        return false;
    };
    let theme = match build_export_theme(app, &dlg) {
        Ok(t) => t,
        Err(err) => {
            dlg.error = Some(err);
            app.dialogs.active = ActiveDialog::ThemeExport(dlg);
            return false;
        }
    };
    let json = match export_theme_json(&theme) {
        Ok(j) => j,
        Err(err) => {
            dlg.error = Some(err.to_string());
            app.dialogs.active = ActiveDialog::ThemeExport(dlg);
            return false;
        }
    };
    let path = if dlg.output_path.trim().is_empty() {
        PathBuf::from(format!("{}.json", theme.id))
    } else {
        PathBuf::from(dlg.output_path.trim())
    };
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
        && let Err(err) = fs::create_dir_all(parent)
    {
        dlg.error = Some(format!("Failed to create parent directory: {err}"));
        app.dialogs.active = ActiveDialog::ThemeExport(dlg);
        return false;
    }
    if let Err(err) = fs::write(&path, &json) {
        dlg.error = Some(format!("Failed to write {}: {err}", path.display()));
        app.dialogs.active = ActiveDialog::ThemeExport(dlg);
        return false;
    }
    app.status_message = Some(format!(
        "Exported theme '{}' to {}",
        theme.id,
        path.display()
    ));
    true
}

fn execute_theme_import(
    app: &mut WorkbenchApp,
    apply_after_save: bool,
    safety_confirmed: bool,
) -> bool {
    let presets_dir = resolved_presets_dir(app);
    let ActiveDialog::ThemeImport(mut dlg) = std::mem::take(&mut app.dialogs.active) else {
        return false;
    };

    let decoded = if safety_confirmed {
        match dlg.pending_safety_confirmation.take() {
            Some(pending) => {
                dlg.id_input = pending.target_id;
                pending.decoded
            }
            None => {
                app.dialogs.active = ActiveDialog::ThemeImport(dlg);
                return false;
            }
        }
    } else if let Some(d) = dlg.decoded.clone() {
        d
    } else {
        match decode_source_input(&dlg.source_input) {
            Ok(d) => {
                if dlg.id_input.trim().is_empty() {
                    dlg.id_input = d.theme.id.clone();
                }
                dlg.decoded = Some(d.clone());
                refresh_import_collision(&mut dlg, presets_dir.as_deref());
                d
            }
            Err(err) => {
                dlg.error = Some(err);
                app.dialogs.active = ActiveDialog::ThemeImport(dlg);
                return false;
            }
        }
    };

    let target_id = dlg.id_input.trim().to_owned();
    if let Err(err) = validate_theme_id(&target_id) {
        dlg.error = Some(err.to_string());
        app.dialogs.active = ActiveDialog::ThemeImport(dlg);
        return false;
    }

    if !safety_confirmed && !decoded.safety_warnings.is_empty() {
        dlg.error = None;
        dlg.pending_safety_confirmation = Some(PendingThemeSafetyConfirmation {
            decoded,
            target_id,
            apply_after_save,
            warning_scroll: 0,
            selected_action: 1, // Default focus to ( Cancel )!
        });
        app.dialogs.active = ActiveDialog::ThemeImport(dlg);
        return false;
    }

    let Some(dir) = presets_dir else {
        dlg.error = Some("No presets directory available to save theme.".to_owned());
        app.dialogs.active = ActiveDialog::ThemeImport(dlg);
        return false;
    };

    let mut theme = decoded.theme;
    theme.id = target_id;
    let outcome = match save_theme_preset(&dir, &theme, true) {
        Ok(o) => o,
        Err(err) => {
            dlg.error = Some(err.to_string());
            app.dialogs.active = ActiveDialog::ThemeImport(dlg);
            return false;
        }
    };

    // Reload catalog immediately and ensure the newly saved preset is visible and selected.
    reload_themes_catalog(app);
    if !app.themes.filter_kind.matches(theme.kind) {
        app.themes.filter_kind = ThemeFilterKind::All;
    }
    if let Some(idx) = app
        .themes
        .catalog
        .presets
        .iter()
        .position(|p| p.id == theme.id)
    {
        app.themes.selected_preset = idx;
        ensure_theme_visible(app);
        if apply_after_save {
            let preset = app.themes.catalog.presets[idx].clone();
            let result = apply_preset_preserving_local(&app.config, &preset, app.themes.apply_mode);
            app.mutate_config(|cfg| *cfg = result.config);
            app.themes.staged_preview = None;
            app.status_message = Some(format!(
                "Imported and applied theme '{}' ({})",
                preset.name, preset.id
            ));
        } else {
            stage_theme_preview(app, idx);
            app.status_message = Some(format!(
                "Saved theme '{}' to {}",
                theme.id,
                outcome.path.display()
            ));
        }
    } else {
        app.status_message = Some(format!(
            "Saved theme '{}' to {}",
            theme.id,
            outcome.path.display()
        ));
    }

    true
}

/// Handles keyboard input when [`ActiveDialog::ThemeExport`] is open.
pub fn handle_theme_export_key(app: &mut WorkbenchApp, code: KeyCode) {
    match code {
        KeyCode::Esc => app.dialogs.close(),
        KeyCode::Up | KeyCode::Char('k') => {
            if let ActiveDialog::ThemeExport(ref mut dlg) = app.dialogs.active {
                dlg.selected_row = dlg.selected_row.saturating_sub(1);
            }
        }
        KeyCode::Down | KeyCode::Char('j') => {
            if let ActiveDialog::ThemeExport(ref mut dlg) = app.dialogs.active {
                dlg.selected_row = (dlg.selected_row + 1).min(7);
            }
        }
        KeyCode::Tab => {
            if let ActiveDialog::ThemeExport(ref mut dlg) = app.dialogs.active {
                if dlg.selected_row == 7 {
                    dlg.selected_action = (dlg.selected_action + 1) % 3;
                } else {
                    dlg.selected_row = 7;
                }
            }
        }
        KeyCode::Left | KeyCode::Char('h') => {
            let mut switched_source = false;
            if let ActiveDialog::ThemeExport(ref mut dlg) = app.dialogs.active {
                match dlg.selected_row {
                    0 => {
                        dlg.source = match dlg.source {
                            ThemeExportSource::ActiveConfig => ThemeExportSource::SelectedPreset,
                            ThemeExportSource::SelectedPreset => ThemeExportSource::ActiveConfig,
                        };
                        switched_source = true;
                    }
                    1 if dlg.source == ThemeExportSource::ActiveConfig => {
                        dlg.kind = cycle_theme_kind(dlg.kind, -1);
                        dlg.error = None;
                    }
                    5 if dlg.source == ThemeExportSource::ActiveConfig
                        && dlg.kind != ThemeKind::Color =>
                    {
                        dlg.include_title = !dlg.include_title;
                    }
                    7 => {
                        dlg.selected_action = dlg.selected_action.saturating_sub(1);
                    }
                    _ => {}
                }
            }
            if switched_source {
                let ActiveDialog::ThemeExport(mut dlg) = std::mem::take(&mut app.dialogs.active)
                else {
                    return;
                };
                sync_export_source_fields(app, &mut dlg);
                app.dialogs.active = ActiveDialog::ThemeExport(dlg);
            }
        }
        KeyCode::Right | KeyCode::Char('l') => {
            let mut switched_source = false;
            if let ActiveDialog::ThemeExport(ref mut dlg) = app.dialogs.active {
                match dlg.selected_row {
                    0 => {
                        dlg.source = match dlg.source {
                            ThemeExportSource::ActiveConfig => ThemeExportSource::SelectedPreset,
                            ThemeExportSource::SelectedPreset => ThemeExportSource::ActiveConfig,
                        };
                        switched_source = true;
                    }
                    1 if dlg.source == ThemeExportSource::ActiveConfig => {
                        dlg.kind = cycle_theme_kind(dlg.kind, 1);
                        dlg.error = None;
                    }
                    5 if dlg.source == ThemeExportSource::ActiveConfig
                        && dlg.kind != ThemeKind::Color =>
                    {
                        dlg.include_title = !dlg.include_title;
                    }
                    7 => {
                        dlg.selected_action = (dlg.selected_action + 1).min(2);
                    }
                    _ => {}
                }
            }
            if switched_source {
                let ActiveDialog::ThemeExport(mut dlg) = std::mem::take(&mut app.dialogs.active)
                else {
                    return;
                };
                sync_export_source_fields(app, &mut dlg);
                app.dialogs.active = ActiveDialog::ThemeExport(dlg);
            }
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            let (selected_row, selected_action, source, id, name, desc, path) =
                if let ActiveDialog::ThemeExport(ref dlg) = app.dialogs.active {
                    (
                        dlg.selected_row,
                        dlg.selected_action,
                        dlg.source,
                        dlg.id.clone(),
                        dlg.name.clone(),
                        dlg.description.clone(),
                        dlg.output_path.clone(),
                    )
                } else {
                    return;
                };
            match selected_row {
                0 | 1 | 5 => handle_theme_export_key(app, KeyCode::Right),
                2 if source == ThemeExportSource::ActiveConfig => {
                    app.text_buffer = id;
                    app.text_capture = TextCapture::ThemeExportId;
                }
                3 if source == ThemeExportSource::ActiveConfig => {
                    app.text_buffer = name;
                    app.text_capture = TextCapture::ThemeExportName;
                }
                4 if source == ThemeExportSource::ActiveConfig => {
                    app.text_buffer = desc;
                    app.text_capture = TextCapture::ThemeExportDescription;
                }
                6 => {
                    app.text_buffer = path;
                    app.text_capture = TextCapture::ThemeExportPath;
                }
                7 => match selected_action {
                    0 => {
                        execute_theme_export_copy(app);
                    }
                    1 => {
                        execute_theme_export_save_json(app);
                    }
                    _ => app.dialogs.close(),
                },
                _ => {}
            }
        }
        _ => {}
    }
}

/// Handles keyboard input when [`ActiveDialog::ThemeImport`] is open.
pub fn handle_theme_import_key(app: &mut WorkbenchApp, code: KeyCode) {
    let has_pending = matches!(
        app.dialogs.active,
        ActiveDialog::ThemeImport(ref d) if d.pending_safety_confirmation.is_some()
    );

    if has_pending {
        match code {
            KeyCode::Esc => {
                if let ActiveDialog::ThemeImport(ref mut dlg) = app.dialogs.active {
                    dlg.pending_safety_confirmation = None;
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if let ActiveDialog::ThemeImport(ref mut dlg) = app.dialogs.active
                    && let Some(ref mut pending) = dlg.pending_safety_confirmation
                {
                    pending.warning_scroll = pending.warning_scroll.saturating_sub(1);
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if let ActiveDialog::ThemeImport(ref mut dlg) = app.dialogs.active
                    && let Some(ref mut pending) = dlg.pending_safety_confirmation
                {
                    let max_scroll = pending.decoded.safety_warnings.len().saturating_sub(1);
                    pending.warning_scroll = (pending.warning_scroll + 1).min(max_scroll);
                }
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Char('h' | 'l') | KeyCode::Tab => {
                if let ActiveDialog::ThemeImport(ref mut dlg) = app.dialogs.active
                    && let Some(ref mut pending) = dlg.pending_safety_confirmation
                {
                    pending.selected_action = 1 - pending.selected_action.min(1);
                }
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                let (action, apply_after_save) =
                    if let ActiveDialog::ThemeImport(ref dlg) = app.dialogs.active {
                        dlg.pending_safety_confirmation
                            .as_ref()
                            .map_or((1, false), |p| (p.selected_action, p.apply_after_save))
                    } else {
                        (1, false)
                    };
                if action == 0 {
                    execute_theme_import(app, apply_after_save, true);
                } else if let ActiveDialog::ThemeImport(ref mut dlg) = app.dialogs.active {
                    dlg.pending_safety_confirmation = None;
                }
            }
            _ => {}
        }
        return;
    }

    match code {
        KeyCode::Esc => app.dialogs.close(),
        KeyCode::Up | KeyCode::Char('k') => {
            if let ActiveDialog::ThemeImport(ref mut dlg) = app.dialogs.active {
                dlg.selected_row = dlg.selected_row.saturating_sub(1);
            }
        }
        KeyCode::Down | KeyCode::Char('j') => {
            if let ActiveDialog::ThemeImport(ref mut dlg) = app.dialogs.active {
                dlg.selected_row = (dlg.selected_row + 1).min(2);
            }
        }
        KeyCode::Tab => {
            if let ActiveDialog::ThemeImport(ref mut dlg) = app.dialogs.active {
                if dlg.selected_row == 2 {
                    dlg.selected_action = (dlg.selected_action + 1) % 3;
                } else {
                    dlg.selected_row = 2;
                }
            }
        }
        KeyCode::Left | KeyCode::Char('h') => {
            if let ActiveDialog::ThemeImport(ref mut dlg) = app.dialogs.active
                && dlg.selected_row == 2
            {
                dlg.selected_action = dlg.selected_action.saturating_sub(1);
            }
        }
        KeyCode::Right | KeyCode::Char('l') => {
            if let ActiveDialog::ThemeImport(ref mut dlg) = app.dialogs.active
                && dlg.selected_row == 2
            {
                dlg.selected_action = (dlg.selected_action + 1).min(2);
            }
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            let (selected_row, selected_action, source_input, id_input) =
                if let ActiveDialog::ThemeImport(ref dlg) = app.dialogs.active {
                    (
                        dlg.selected_row,
                        dlg.selected_action,
                        dlg.source_input.clone(),
                        dlg.id_input.clone(),
                    )
                } else {
                    return;
                };
            match selected_row {
                0 => {
                    app.text_buffer = source_input;
                    app.text_capture = TextCapture::ThemeImportSource;
                }
                1 => {
                    app.text_buffer = id_input;
                    app.text_capture = TextCapture::ThemeImportId;
                }
                _ => match selected_action {
                    0 => {
                        execute_theme_import(app, false, false);
                    }
                    1 => {
                        execute_theme_import(app, true, false);
                    }
                    _ => app.dialogs.close(),
                },
            }
        }
        _ => {}
    }
}

/// Handles mouse clicks inside [`ActiveDialog::ThemeExport`].
pub fn handle_theme_export_click(app: &mut WorkbenchApp, col: u16, row: u16) -> bool {
    let ActiveDialog::ThemeExport(dlg) = app.dialogs.active.clone() else {
        return false;
    };
    if rect_contains(dlg.close_button_rect, col, row) {
        app.dialogs.close();
        return true;
    }
    if !rect_contains(dlg.window_rect, col, row) {
        return true;
    }
    for (idx, rect) in dlg.action_rects.iter().enumerate() {
        if rect_contains(*rect, col, row) {
            if let ActiveDialog::ThemeExport(ref mut d) = app.dialogs.active {
                d.selected_row = 7;
                d.selected_action = idx;
            }
            match idx {
                0 => {
                    execute_theme_export_copy(app);
                }
                1 => {
                    execute_theme_export_save_json(app);
                }
                _ => app.dialogs.close(),
            }
            return true;
        }
    }
    if let Some((row_idx, _)) = dlg
        .row_rects
        .iter()
        .find(|(_, r)| rect_contains(*r, col, row))
    {
        if let ActiveDialog::ThemeExport(ref mut d) = app.dialogs.active {
            d.selected_row = *row_idx;
        }
        handle_theme_export_key(app, KeyCode::Enter);
    }
    true
}

/// Handles mouse clicks inside [`ActiveDialog::ThemeImport`].
pub fn handle_theme_import_click(app: &mut WorkbenchApp, col: u16, row: u16) -> bool {
    let ActiveDialog::ThemeImport(dlg) = app.dialogs.active.clone() else {
        return false;
    };
    if rect_contains(dlg.close_button_rect, col, row) {
        app.dialogs.close();
        return true;
    }
    if !rect_contains(dlg.window_rect, col, row) {
        return true;
    }
    if let Some(ref pending) = dlg.pending_safety_confirmation {
        if rect_contains(dlg.confirm_button_rect, col, row) {
            execute_theme_import(app, pending.apply_after_save, true);
            return true;
        }
        if rect_contains(dlg.cancel_button_rect, col, row) {
            if let ActiveDialog::ThemeImport(ref mut d) = app.dialogs.active {
                d.pending_safety_confirmation = None;
            }
            return true;
        }
        return true;
    }
    for (idx, rect) in dlg.action_rects.iter().enumerate() {
        if rect_contains(*rect, col, row) {
            if let ActiveDialog::ThemeImport(ref mut d) = app.dialogs.active {
                d.selected_row = 2;
                d.selected_action = idx;
            }
            match idx {
                0 => {
                    execute_theme_import(app, false, false);
                }
                1 => {
                    execute_theme_import(app, true, false);
                }
                _ => app.dialogs.close(),
            }
            return true;
        }
    }
    if let Some((row_idx, _)) = dlg
        .row_rects
        .iter()
        .find(|(_, r)| rect_contains(*r, col, row))
    {
        if let ActiveDialog::ThemeImport(ref mut d) = app.dialogs.active {
            d.selected_row = *row_idx;
        }
        handle_theme_import_key(app, KeyCode::Enter);
    }
    true
}

/// Handles mouse scroll wheel inside Theme Export or Theme Import modals.
pub fn handle_theme_dialog_scroll(app: &mut WorkbenchApp, delta: isize) {
    match app.dialogs.active {
        ActiveDialog::ThemeExport(ref mut dlg) => {
            if delta > 0 {
                dlg.scroll_offset = dlg
                    .scroll_offset
                    .saturating_add(delta.unsigned_abs())
                    .min(6);
            } else if delta < 0 {
                dlg.scroll_offset = dlg.scroll_offset.saturating_sub(delta.unsigned_abs());
            }
        }
        ActiveDialog::ThemeImport(ref mut dlg) => {
            if let Some(ref mut pending) = dlg.pending_safety_confirmation {
                let max_scroll = pending.decoded.safety_warnings.len().saturating_sub(1);
                if delta > 0 {
                    pending.warning_scroll = pending
                        .warning_scroll
                        .saturating_add(delta.unsigned_abs())
                        .min(max_scroll);
                } else if delta < 0 {
                    pending.warning_scroll =
                        pending.warning_scroll.saturating_sub(delta.unsigned_abs());
                }
            }
        }
        _ => {}
    }
}

fn centered_modal_rect(bounds: Rect, max_w: u16, desired_h: u16) -> Rect {
    let width = bounds
        .width
        .saturating_sub(2)
        .min(max_w)
        .max(bounds.width.min(20));
    let height = bounds.height.min(desired_h).max(bounds.height.min(6));
    let x = bounds
        .x
        .saturating_add(bounds.width.saturating_sub(width) / 2);
    let y = bounds
        .y
        .saturating_add(bounds.height.saturating_sub(height) / 2);
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn render_close_button(frame: &mut Frame<'_>, window_rect: Rect) -> Rect {
    let close_span = action_pill_span("\u{00d7} Close", Color::LightRed, true);
    let close_w = u16::try_from(display_width_plain(close_span.content.as_ref())).unwrap_or(11);
    if window_rect.width >= close_w.saturating_add(4) {
        let close_rect = Rect {
            x: window_rect
                .right()
                .saturating_sub(close_w.saturating_add(1)),
            y: window_rect.y,
            width: close_w,
            height: 1,
        };
        frame.render_widget(Paragraph::new(close_span), close_rect);
        close_rect
    } else {
        Rect::default()
    }
}

fn clip_text(s: &str, max_w: usize) -> String {
    truncate_to_width(s, max_w).text
}

fn render_fixed_modal_button(
    label: &str,
    selected: bool,
    unselected_fg: Color,
    selected_fg: Color,
    selected_bg: Color,
    slot_w: u16,
    icons: TuiIcons,
) -> Line<'static> {
    if !selected {
        return Line::from(action_pill_span(label, unselected_fg, false));
    }
    let pill_w = soft_pill_width(label, true, icons);
    if slot_w >= pill_w.saturating_add(2) {
        Line::from(action_button_slot_spans(
            label,
            true,
            unselected_fg,
            false,
            selected_fg,
            selected_bg,
            None,
            true,
            icons,
        ))
    } else if slot_w >= pill_w {
        Line::from(selected_action_pill_spans(
            label,
            selected_fg,
            selected_bg,
            None,
            icons,
        ))
    } else {
        Line::from(Span::styled(
            label.to_owned(),
            Style::default()
                .fg(selected_fg)
                .bg(selected_bg)
                .add_modifier(Modifier::BOLD),
        ))
    }
}

fn render_fixed_buttons_row<const N: usize>(
    frame: &mut Frame<'_>,
    row: Rect,
    labels: &[&str; N],
    focused: bool,
    selected: usize,
    icons: TuiIcons,
    out_rects: &mut [Rect; N],
) {
    let mut cursor = row.x;
    let right = row.right();
    for (idx, label) in labels.iter().enumerate() {
        let slot_w = u16::try_from(display_width_plain(label).saturating_add(4)).unwrap_or(0);
        let w = slot_w.min(right.saturating_sub(cursor));
        let rect = Rect {
            x: cursor,
            y: row.y,
            width: w,
            height: u16::from(w > 0),
        };
        out_rects[idx] = rect;
        if w > 0 {
            let line = render_fixed_modal_button(
                label,
                focused && idx == selected,
                Color::White,
                Color::Black,
                Color::Cyan,
                w,
                icons,
            );
            frame.render_widget(Paragraph::new(line), rect);
        }
        cursor = cursor.saturating_add(w).saturating_add(1).min(right);
    }
}

/// Renders [`ActiveDialog::ThemeExport`] using Option A rounded chrome.
pub fn render_theme_export_dialog(frame: &mut Frame<'_>, app: &mut WorkbenchApp, bounds: Rect) {
    let icons = app.icons();
    let capture = app.text_capture.clone();
    let typed_buf = app.text_buffer.clone();
    let live_share = if let ActiveDialog::ThemeExport(ref dlg) = app.dialogs.active {
        build_export_theme(app, dlg)
            .and_then(|theme| encode_theme_share(&theme).map_err(|err| err.to_string()))
    } else {
        return;
    };

    let ActiveDialog::ThemeExport(ref mut dlg) = app.dialogs.active else {
        return;
    };
    dlg.row_rects.clear();
    dlg.action_rects = [Rect::default(); 3];

    let window_rect = centered_modal_rect(bounds, 82, 15);
    dlg.window_rect = window_rect;
    frame.render_widget(Clear, window_rect);

    let title = if window_rect.width >= 42 {
        " Export Theme (Share / .json) "
    } else {
        " Export Theme "
    };
    let block = rounded_block(
        title,
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    );
    let inner = block.inner(window_rect);
    frame.render_widget(block, window_rect);
    dlg.close_button_rect = render_close_button(frame, window_rect);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let key_style = Style::default().fg(Color::Gray);
    let editable = dlg.source == ThemeExportSource::ActiveConfig;

    let text_span =
        |active: bool, value: &str, placeholder: &str, is_editable: bool| -> Span<'static> {
            if active {
                Span::styled(
                    format!("{typed_buf}_"),
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )
            } else if value.is_empty() {
                Span::styled(placeholder.to_owned(), Style::default().fg(Color::DarkGray))
            } else if is_editable {
                Span::styled(
                    value.to_owned(),
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                Span::styled(value.to_owned(), Style::default().fg(Color::Gray))
            }
        };

    let sel0 = dlg.selected_row == 0;
    let is_active = dlg.source == ThemeExportSource::ActiveConfig;
    let (active_lbl, preset_lbl) = if inner.width >= 48 {
        ("Active Config", "Selected Preset")
    } else {
        ("Active", "Preset")
    };
    let mut source_spans = soft_pill_spans_on_bg(
        active_lbl,
        if is_active { Color::Black } else { Color::Gray },
        if is_active { Color::Cyan } else { Color::Reset },
        is_active,
        is_active,
        sel0.then_some(Color::DarkGray),
        icons,
    );
    source_spans.push(Span::raw(" "));
    source_spans.extend(soft_pill_spans_on_bg(
        preset_lbl,
        if !is_active {
            Color::Black
        } else {
            Color::Gray
        },
        if !is_active {
            Color::Cyan
        } else {
            Color::Reset
        },
        !is_active,
        !is_active,
        sel0.then_some(Color::DarkGray),
        icons,
    ));

    let sel1 = dlg.selected_row == 1;
    let kind_text = if editable {
        stepper_text(theme_kind_name(dlg.kind))
    } else {
        theme_kind_name(dlg.kind).to_owned()
    };

    let sel5 = dlg.selected_row == 5;
    let title_spans = if dlg.kind == ThemeKind::Color {
        vec![Span::styled(
            "(n/a for Color)",
            Style::default().fg(Color::DarkGray),
        )]
    } else if editable {
        semantic_switch_spans(dlg.include_title, "On", "Off", icons)
    } else {
        vec![Span::styled(
            if dlg.include_title { "Yes" } else { "No" },
            Style::default().fg(Color::Gray),
        )]
    };

    let path_placeholder = format!("{}.json", dlg.id.trim());
    let form_rows: [Line<'static>; 7] = [
        split_form_row_line(
            icons.row_prefix(sel0),
            "Source",
            key_style,
            source_spans,
            inner.width,
            sel0,
            icons,
        )
        .0,
        split_form_row_line(
            icons.row_prefix(sel1),
            "Kind",
            key_style,
            vec![Span::styled(
                kind_text,
                Style::default().fg(if editable { Color::White } else { Color::Gray }),
            )],
            inner.width,
            sel1,
            icons,
        )
        .0,
        split_form_row_line(
            icons.row_prefix(dlg.selected_row == 2),
            "ID",
            key_style,
            vec![text_span(
                capture == TextCapture::ThemeExportId,
                &dlg.id,
                DEFAULT_EXPORT_THEME_ID,
                editable,
            )],
            inner.width,
            dlg.selected_row == 2,
            icons,
        )
        .0,
        split_form_row_line(
            icons.row_prefix(dlg.selected_row == 3),
            "Name",
            key_style,
            vec![text_span(
                capture == TextCapture::ThemeExportName,
                &dlg.name,
                DEFAULT_EXPORT_THEME_NAME,
                editable,
            )],
            inner.width,
            dlg.selected_row == 3,
            icons,
        )
        .0,
        split_form_row_line(
            icons.row_prefix(dlg.selected_row == 4),
            "Description",
            key_style,
            vec![text_span(
                capture == TextCapture::ThemeExportDescription,
                &dlg.description,
                DEFAULT_EXPORT_THEME_DESCRIPTION,
                editable,
            )],
            inner.width,
            dlg.selected_row == 4,
            icons,
        )
        .0,
        split_form_row_line(
            icons.row_prefix(sel5),
            "Include Title",
            key_style,
            title_spans,
            inner.width,
            sel5,
            icons,
        )
        .0,
        split_form_row_line(
            icons.row_prefix(dlg.selected_row == 6),
            "JSON Path",
            key_style,
            vec![text_span(
                capture == TextCapture::ThemeExportPath,
                &dlg.output_path,
                &path_placeholder,
                true,
            )],
            inner.width,
            dlg.selected_row == 6,
            icons,
        )
        .0,
    ];

    // Reserve 1 row for buttons, 1 row for share preview (and optional 1 row for error).
    let has_error = dlg.error.is_some();
    let footer_rows = u16::from(has_error) + 2; // preview + buttons (+ optional error)
    let form_h = usize::from(inner.height.saturating_sub(footer_rows)).max(1);
    if dlg.selected_row < 7 {
        if dlg.selected_row < dlg.scroll_offset {
            dlg.scroll_offset = dlg.selected_row;
        } else if dlg.selected_row >= dlg.scroll_offset + form_h {
            dlg.scroll_offset = dlg.selected_row + 1 - form_h;
        }
    }
    let max_scroll = form_rows.len().saturating_sub(form_h);
    dlg.scroll_offset = dlg.scroll_offset.min(max_scroll);

    for (offset, (idx, line)) in form_rows
        .into_iter()
        .enumerate()
        .skip(dlg.scroll_offset)
        .take(form_h)
        .enumerate()
    {
        let row_y = inner.y.saturating_add(u16::try_from(offset).unwrap_or(0));
        if row_y >= inner.bottom().saturating_sub(footer_rows.min(inner.height)) {
            break;
        }
        let rect = Rect {
            x: inner.x,
            y: row_y,
            width: inner.width,
            height: 1,
        };
        dlg.row_rects.push((idx, rect));
        if idx == dlg.selected_row {
            frame.render_widget(
                Paragraph::new(selected_row_line(line, rect.width, icons)),
                rect,
            );
        } else {
            frame.render_widget(Paragraph::new(line), rect);
        }
    }

    let btn_y = inner.bottom().saturating_sub(1);
    let preview_y = btn_y.saturating_sub(1 + u16::from(has_error));
    if preview_y >= inner.y && preview_y < btn_y {
        let preview_line = match live_share {
            Ok(ref token) => {
                let prefix = "Share: ";
                let avail = usize::from(inner.width).saturating_sub(prefix.len());
                let shown = clip_text(token, avail);
                Line::from(vec![
                    Span::styled(prefix, Style::default().fg(Color::Gray)),
                    Span::styled(shown, Style::default().fg(Color::Cyan)),
                ])
            }
            Err(ref err) => Line::from(Span::styled(
                clip_text(&format!("Share error: {err}"), usize::from(inner.width)),
                Style::default().fg(Color::LightRed),
            )),
        };
        frame.render_widget(
            Paragraph::new(preview_line),
            Rect {
                x: inner.x,
                y: preview_y,
                width: inner.width,
                height: 1,
            },
        );
    }

    if let Some(ref err) = dlg.error {
        let err_y = btn_y.saturating_sub(1);
        if err_y >= inner.y && err_y < btn_y {
            frame.render_widget(
                Paragraph::new(Span::styled(
                    clip_text(&format!("Error: {err}"), usize::from(inner.width)),
                    Style::default().fg(Color::LightRed),
                )),
                Rect {
                    x: inner.x,
                    y: err_y,
                    width: inner.width,
                    height: 1,
                },
            );
        }
    }

    let wide_labels = ["Copy Share", "Save .json", "Close"];
    let compact_labels = ["Copy", "Save", "Close"];
    let labels = if inner.width >= 39 {
        &wide_labels
    } else {
        &compact_labels
    };
    render_fixed_buttons_row(
        frame,
        Rect {
            x: inner.x,
            y: btn_y,
            width: inner.width,
            height: 1,
        },
        labels,
        dlg.selected_row == 7,
        dlg.selected_action,
        icons,
        &mut dlg.action_rects,
    );
}

/// Renders [`ActiveDialog::ThemeImport`] using Option A rounded chrome.
pub fn render_theme_import_dialog(frame: &mut Frame<'_>, app: &mut WorkbenchApp, bounds: Rect) {
    let icons = app.icons();
    let capture = app.text_capture.clone();
    let typed_buf = app.text_buffer.clone();
    let ActiveDialog::ThemeImport(ref mut dlg) = app.dialogs.active else {
        return;
    };
    dlg.row_rects.clear();
    dlg.action_rects = [Rect::default(); 3];
    dlg.confirm_button_rect = Rect::default();
    dlg.cancel_button_rect = Rect::default();

    let desired_h = if dlg.pending_safety_confirmation.is_some() {
        15
    } else {
        12
    };
    let window_rect = centered_modal_rect(bounds, 82, desired_h);
    dlg.window_rect = window_rect;
    frame.render_widget(Clear, window_rect);

    let title = if dlg.pending_safety_confirmation.is_some() {
        if window_rect.width >= 58 {
            " Theme Import Safety Confirmation (custom_command) "
        } else {
            " Import Safety Confirmation "
        }
    } else if window_rect.width >= 44 {
        " Import Theme (agyt1z: / .json) "
    } else {
        " Import Theme "
    };
    let border_color = if dlg.pending_safety_confirmation.is_some() {
        Color::Yellow
    } else {
        Color::Cyan
    };
    let block = rounded_block(
        title,
        Style::default()
            .fg(border_color)
            .add_modifier(Modifier::BOLD),
    );
    let inner = block.inner(window_rect);
    frame.render_widget(block, window_rect);
    dlg.close_button_rect = render_close_button(frame, window_rect);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    if let Some(ref pending) = dlg.pending_safety_confirmation {
        let warnings = &pending.decoded.safety_warnings;
        let warn_header = format!(
            "{} {} custom_command entry(s) detected. Review before saving:",
            icons.status_warn,
            warnings.len()
        );
        frame.render_widget(
            Paragraph::new(Span::styled(
                clip_text(&warn_header, usize::from(inner.width)),
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )),
            Rect {
                x: inner.x,
                y: inner.y,
                width: inner.width,
                height: 1,
            },
        );

        let list_h = inner.height.saturating_sub(2);
        let start = pending.warning_scroll.min(warnings.len().saturating_sub(1));
        for row_off in 0..list_h {
            let Some(w) = warnings.get(start + usize::from(row_off)) else {
                break;
            };
            let line_text = format!("- {}: {} ({})", w.location, w.summary, w.widget_type);
            frame.render_widget(
                Paragraph::new(Span::styled(
                    clip_text(&line_text, usize::from(inner.width)),
                    Style::default().fg(Color::White),
                )),
                Rect {
                    x: inner.x,
                    y: inner.y.saturating_add(1).saturating_add(row_off),
                    width: inner.width,
                    height: 1,
                },
            );
        }

        let btn_y = inner.bottom().saturating_sub(1);
        let confirm_label = if inner.width >= 30 {
            "Confirm Import"
        } else {
            "Confirm"
        };
        let cancel_label = "Cancel";
        let confirm_w = u16::try_from(display_width_plain(confirm_label).saturating_add(4))
            .unwrap_or(18)
            .min(inner.width);
        let cancel_w = u16::try_from(display_width_plain(cancel_label).saturating_add(4))
            .unwrap_or(10)
            .min(inner.width.saturating_sub(confirm_w.saturating_add(1)));

        let confirm_rect = Rect {
            x: inner.x,
            y: btn_y,
            width: confirm_w,
            height: 1,
        };
        let cancel_rect = Rect {
            x: inner.x.saturating_add(confirm_w).saturating_add(1),
            y: btn_y,
            width: cancel_w,
            height: 1,
        };
        dlg.confirm_button_rect = confirm_rect;
        dlg.cancel_button_rect = cancel_rect;

        let confirm_line = render_fixed_modal_button(
            confirm_label,
            pending.selected_action == 0,
            Color::Green,
            Color::Black,
            Color::Green,
            confirm_w,
            icons,
        );
        frame.render_widget(Paragraph::new(confirm_line), confirm_rect);
        if cancel_w > 0 {
            let cancel_line = render_fixed_modal_button(
                cancel_label,
                pending.selected_action == 1,
                Color::Gray,
                Color::Black,
                Color::Yellow,
                cancel_w,
                icons,
            );
            frame.render_widget(Paragraph::new(cancel_line), cancel_rect);
        }
        return;
    }

    let key_style = Style::default().fg(Color::Gray);
    let sel0 = dlg.selected_row == 0;
    let src_max = usize::from(inner.width).saturating_sub(14).max(8);
    let source_span = if capture == TextCapture::ThemeImportSource {
        let shown = clip_text(&format!("{typed_buf}_"), src_max);
        Span::styled(
            shown,
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
    } else if dlg.source_input.is_empty() {
        Span::styled(
            "(paste agyt1z: or .json path)",
            Style::default().fg(Color::DarkGray),
        )
    } else {
        Span::styled(
            clip_text(&dlg.source_input, src_max),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )
    };
    let row0 = split_form_row_line(
        icons.row_prefix(sel0),
        "Source",
        key_style,
        vec![source_span],
        inner.width,
        sel0,
        icons,
    )
    .0;

    let sel1 = dlg.selected_row == 1;
    let id_span = if capture == TextCapture::ThemeImportId {
        Span::styled(
            format!("{typed_buf}_"),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
    } else if dlg.id_input.is_empty() {
        Span::styled("(auto from theme)", Style::default().fg(Color::DarkGray))
    } else {
        Span::styled(
            dlg.id_input.clone(),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )
    };
    let row1 = split_form_row_line(
        icons.row_prefix(sel1),
        "ID",
        key_style,
        vec![id_span],
        inner.width,
        sel1,
        icons,
    )
    .0;

    let btn_y = inner.bottom().saturating_sub(1);
    for (idx, line) in [row0, row1].into_iter().enumerate() {
        let y = inner.y.saturating_add(u16::try_from(idx).unwrap_or(0));
        if y >= btn_y {
            break;
        }
        let rect = Rect {
            x: inner.x,
            y,
            width: inner.width,
            height: 1,
        };
        dlg.row_rects.push((idx, rect));
        if idx == dlg.selected_row {
            frame.render_widget(
                Paragraph::new(selected_row_line(line, rect.width, icons)),
                rect,
            );
        } else {
            frame.render_widget(Paragraph::new(line), rect);
        }
    }

    let mut info_y = inner.y.saturating_add(2);
    if let Some(ref decoded) = dlg.decoded
        && info_y < btn_y
    {
        let fmt_label = match decoded.format {
            ThemeInputFormat::ShareString => "agyt1z:",
            ThemeInputFormat::Json => ".json",
        };
        let summary = format!(
            "Detected ({fmt_label}): {} · {} · {} line(s)",
            decoded.theme.name,
            theme_kind_name(decoded.theme.kind),
            decoded.theme.lines.len()
        );
        frame.render_widget(
            Paragraph::new(Span::styled(
                clip_text(&summary, usize::from(inner.width)),
                Style::default().fg(Color::Cyan),
            )),
            Rect {
                x: inner.x,
                y: info_y,
                width: inner.width,
                height: 1,
            },
        );
        info_y = info_y.saturating_add(1);
        if !decoded.theme.tags.is_empty() && info_y < btn_y {
            let tags_line = format!("Tags: {}", decoded.theme.tags.join(", "));
            frame.render_widget(
                Paragraph::new(Span::styled(
                    clip_text(&tags_line, usize::from(inner.width)),
                    Style::default().fg(Color::Gray),
                )),
                Rect {
                    x: inner.x,
                    y: info_y,
                    width: inner.width,
                    height: 1,
                },
            );
            info_y = info_y.saturating_add(1);
        }
    }

    if let Some(ref col) = dlg.collision
        && (col.user_file_exists || col.overrides_builtin)
        && info_y < btn_y
    {
        let msg = match (col.user_file_exists, col.overrides_builtin) {
            (true, true) => format!(
                "{} Overwrites existing user preset '{}.json' & overrides built-in '{}'",
                icons.status_warn, col.id, col.id
            ),
            (true, false) => format!(
                "{} Overwrites existing user preset '{}.json'",
                icons.status_warn, col.id
            ),
            (false, true) => format!(
                "{} Overrides built-in preset '{}'",
                icons.status_warn, col.id
            ),
            (false, false) => String::new(),
        };
        frame.render_widget(
            Paragraph::new(Span::styled(
                clip_text(&msg, usize::from(inner.width)),
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )),
            Rect {
                x: inner.x,
                y: info_y,
                width: inner.width,
                height: 1,
            },
        );
        info_y = info_y.saturating_add(1);
    }

    if let Some(ref err) = dlg.error
        && info_y < btn_y
    {
        frame.render_widget(
            Paragraph::new(Span::styled(
                clip_text(&format!("Error: {err}"), usize::from(inner.width)),
                Style::default().fg(Color::LightRed),
            )),
            Rect {
                x: inner.x,
                y: info_y,
                width: inner.width,
                height: 1,
            },
        );
    }

    let wide_labels = ["Save to Themes", "Save & Apply", "Cancel"];
    let compact_labels = ["Save", "Apply", "Cancel"];
    let labels = if inner.width >= 48 {
        &wide_labels
    } else {
        &compact_labels
    };
    render_fixed_buttons_row(
        frame,
        Rect {
            x: inner.x,
            y: btn_y,
            width: inner.width,
            height: 1,
        },
        labels,
        dlg.selected_row == 2,
        dlg.selected_action,
        icons,
        &mut dlg.action_rects,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osc52_clipboard_sequence_uses_standard_base64_and_bel_terminator() {
        let seq = encode_osc52_clipboard("agyt1z:abc");
        assert_eq!(seq, "\x1b]52;c;YWd5dDF6OmFiYw==\x07");
        assert_eq!(encode_standard_base64(b""), "");
        assert_eq!(encode_standard_base64(b"f"), "Zg==");
        assert_eq!(encode_standard_base64(b"fo"), "Zm8=");
        assert_eq!(encode_standard_base64(b"foo"), "Zm9v");
    }
}
