//! Modal dialogs: Import/Export (`F6`/`I`/`E`), `F8` Corrupt Overwrite, Dirty Quit Guard,
//! Host Conflict Confirmation, and `?` Help Overlay.

use std::fs;
use std::path::PathBuf;

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Wrap};

use crate::config::{
    ConfigStatus, ImportMode, LOCAL_METADATA_KEY, SaveOptions, export_portable, import_config,
    save_config,
};
use crate::render::display_width_plain;
use crate::tui::app::{
    ActiveDialog, HelpDialog, HostConflictAction, ImportExportDialog, PendingImportConfirmation,
    QuitGuardDialog, TextCapture, TransferDialogMode, WorkbenchApp,
};
use crate::tui::host_tab::{install_host_hook, uninstall_host_hook};
use crate::tui::icons::TuiIcons;
use crate::tui::interaction::rect_contains;
use crate::tui::style::{
    action_button_slot_spans, action_pill_span, rounded_block, selected_action_pill_spans,
    selected_row_line, soft_pill_spans_on_bg, soft_pill_width, split_form_row_line,
};
use crate::tui::theme_dialogs::{
    handle_theme_dialog_scroll, handle_theme_export_click, handle_theme_export_key,
    handle_theme_import_click, handle_theme_import_key, render_theme_export_dialog,
    render_theme_import_dialog,
};

/// Opens the Import/Export modal (`F6`, `I`, or `E`).
pub fn open_import_export_dialog(app: &mut WorkbenchApp, mode: TransferDialogMode) {
    if app.is_text_input_active() {
        app.cancel_text_capture();
    }
    app.dialogs.active = ActiveDialog::ImportExport(Box::new(ImportExportDialog {
        mode,
        import_mode: ImportMode::Replace,
        path_input: String::new(),
        pending_safety_confirmation: None,
        error: None,
        selected_row: 2,
        window_rect: Rect::default(),
        close_button_rect: Rect::default(),
        row_rects: Vec::new(),
        confirm_button_rect: Rect::default(),
        cancel_button_rect: Rect::default(),
    }));
}

/// Opens the dirty-state Quit Guard modal (`q` when `app.is_dirty()`).
pub fn open_quit_guard_dialog(app: &mut WorkbenchApp) {
    if app.is_text_input_active() {
        app.cancel_text_capture();
    }
    app.dialogs.active = ActiveDialog::QuitGuard(QuitGuardDialog {
        selected_action: 0,
        window_rect: Rect::default(),
        close_button_rect: Rect::default(),
        action_rects: [Rect::default(); 3],
    });
}

/// Opens or toggles the `?` Help overlay.
pub fn open_help_dialog(app: &mut WorkbenchApp) {
    if app.is_text_input_active() {
        app.cancel_text_capture();
    }
    if matches!(app.dialogs.active, ActiveDialog::Help(_)) {
        app.dialogs.close();
    } else {
        app.dialogs.active = ActiveDialog::Help(HelpDialog::default());
    }
}

/// Commits `TextCapture::DialogPath` back into the active [`ImportExportDialog`].
pub fn commit_dialog_text_capture(app: &mut WorkbenchApp) {
    let buffer = std::mem::take(&mut app.text_buffer);
    app.text_capture = TextCapture::None;
    if let ActiveDialog::ImportExport(ref mut dlg) = app.dialogs.active {
        dlg.path_input = buffer;
        dlg.error = None;
        dlg.selected_row = 3; // Advance to [Export] / [Import] action button.
    }
}

/// Executes portable export or import for the active [`ImportExportDialog`].
pub fn execute_import_export(app: &mut WorkbenchApp) -> bool {
    let ActiveDialog::ImportExport(mut dlg) = std::mem::take(&mut app.dialogs.active) else {
        return false;
    };

    let trimmed = dlg.path_input.trim();
    if trimmed.is_empty() {
        dlg.error = Some("Please enter a file path first.".to_owned());
        app.dialogs.active = ActiveDialog::ImportExport(dlg);
        return false;
    }
    let path = PathBuf::from(trimmed);

    match dlg.mode {
        TransferDialogMode::Export => {
            let json = match export_portable(&app.config) {
                Ok(j) => j,
                Err(err) => {
                    dlg.error = Some(err.to_string());
                    app.dialogs.active = ActiveDialog::ImportExport(dlg);
                    return false;
                }
            };
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
                && let Err(err) = fs::create_dir_all(parent)
            {
                dlg.error = Some(format!("Failed to create parent directory: {err}"));
                app.dialogs.active = ActiveDialog::ImportExport(dlg);
                return false;
            }
            if let Err(err) = fs::write(&path, &json) {
                dlg.error = Some(format!("Failed to write {}: {err}", path.display()));
                app.dialogs.active = ActiveDialog::ImportExport(dlg);
                return false;
            }
            app.status_message = Some(format!("Exported portable config to {}", path.display()));
            true
        }
        TransferDialogMode::Import => {
            let raw_json = match fs::read_to_string(&path) {
                Ok(s) => s,
                Err(err) => {
                    dlg.error = Some(format!("Failed to read {}: {err}", path.display()));
                    app.dialogs.active = ActiveDialog::ImportExport(dlg);
                    return false;
                }
            };
            let result = match import_config(&app.config, &raw_json, dlg.import_mode) {
                Ok(res) => res,
                Err(err) => {
                    dlg.error = Some(err.to_string());
                    app.dialogs.active = ActiveDialog::ImportExport(dlg);
                    return false;
                }
            };

            if !result.safety_warnings.is_empty() {
                // Mandatory safety confirmation: do NOT mutate app.config yet.
                dlg.error = None;
                dlg.pending_safety_confirmation = Some(PendingImportConfirmation {
                    result,
                    warning_scroll: 0,
                    selected_action: 1, // Default to [Cancel] until explicitly confirmed.
                });
                app.dialogs.active = ActiveDialog::ImportExport(dlg);
                return false;
            }

            apply_imported_config(app, result.config, result.migrated_from);
            true
        }
    }
}

/// Confirms a pending import with v2 `custom_command` warnings and pushes an undoable update.
pub fn confirm_pending_import(app: &mut WorkbenchApp) -> bool {
    let ActiveDialog::ImportExport(mut dlg) = std::mem::take(&mut app.dialogs.active) else {
        return false;
    };
    let Some(pending) = dlg.pending_safety_confirmation.take() else {
        app.dialogs.active = ActiveDialog::ImportExport(dlg);
        return false;
    };
    apply_imported_config(app, pending.result.config, pending.result.migrated_from);
    true
}

fn apply_imported_config(
    app: &mut WorkbenchApp,
    mut imported: crate::config::Config,
    migrated_from: Option<u32>,
) {
    if let Some(local) = app.config.extra.get(LOCAL_METADATA_KEY) {
        imported
            .extra
            .insert(LOCAL_METADATA_KEY.to_owned(), local.clone());
    }
    app.mutate_config(|cfg| *cfg = imported);
    app.status_message = Some(match migrated_from {
        Some(v) => format!("Imported config (migrated from v{v})."),
        None => "Imported config (undoable with Ctrl+Z).".to_owned(),
    });
}

/// Handles keyboard input when any modal in `app.dialogs.active` is open.
pub fn handle_dialog_key(app: &mut WorkbenchApp, code: KeyCode) {
    match app.dialogs.active {
        ActiveDialog::None => {}
        ActiveDialog::ImportExport(_) => handle_import_export_key(app, code),
        ActiveDialog::ThemeExport(_) => handle_theme_export_key(app, code),
        ActiveDialog::ThemeImport(_) => handle_theme_import_key(app, code),
        ActiveDialog::CorruptOverwrite(_) => handle_corrupt_overwrite_key(app, code),
        ActiveDialog::QuitGuard(_) => handle_quit_guard_key(app, code),
        ActiveDialog::Help(_) => handle_help_key(app, code),
        ActiveDialog::HostForceOverwrite(_) => handle_host_force_key(app, code),
    }
}

fn handle_import_export_key(app: &mut WorkbenchApp, code: KeyCode) {
    let has_pending = matches!(
        app.dialogs.active,
        ActiveDialog::ImportExport(ref d) if d.pending_safety_confirmation.is_some()
    );

    if has_pending {
        match code {
            KeyCode::Esc => {
                if let ActiveDialog::ImportExport(ref mut dlg) = app.dialogs.active {
                    dlg.pending_safety_confirmation = None;
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if let ActiveDialog::ImportExport(ref mut dlg) = app.dialogs.active
                    && let Some(ref mut pending) = dlg.pending_safety_confirmation
                {
                    pending.warning_scroll = pending.warning_scroll.saturating_sub(1);
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if let ActiveDialog::ImportExport(ref mut dlg) = app.dialogs.active
                    && let Some(ref mut pending) = dlg.pending_safety_confirmation
                {
                    let max_scroll = pending.result.safety_warnings.len().saturating_sub(1);
                    pending.warning_scroll = (pending.warning_scroll + 1).min(max_scroll);
                }
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Char('h' | 'l') | KeyCode::Tab => {
                if let ActiveDialog::ImportExport(ref mut dlg) = app.dialogs.active
                    && let Some(ref mut pending) = dlg.pending_safety_confirmation
                {
                    pending.selected_action = 1 - pending.selected_action.min(1);
                }
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                let action = if let ActiveDialog::ImportExport(ref dlg) = app.dialogs.active {
                    dlg.pending_safety_confirmation
                        .as_ref()
                        .map_or(1, |p| p.selected_action)
                } else {
                    1
                };
                if action == 0 {
                    confirm_pending_import(app);
                } else if let ActiveDialog::ImportExport(ref mut dlg) = app.dialogs.active {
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
            if let ActiveDialog::ImportExport(ref mut dlg) = app.dialogs.active {
                dlg.selected_row = dlg.selected_row.saturating_sub(1);
            }
        }
        KeyCode::Down | KeyCode::Char('j') => {
            if let ActiveDialog::ImportExport(ref mut dlg) = app.dialogs.active {
                dlg.selected_row = (dlg.selected_row + 1).min(4);
            }
        }
        KeyCode::Left | KeyCode::Char('h') | KeyCode::Right | KeyCode::Char('l') => {
            if let ActiveDialog::ImportExport(ref mut dlg) = app.dialogs.active {
                match dlg.selected_row {
                    0 => {
                        dlg.mode = match dlg.mode {
                            TransferDialogMode::Export => TransferDialogMode::Import,
                            TransferDialogMode::Import => TransferDialogMode::Export,
                        };
                        dlg.error = None;
                    }
                    1 if dlg.mode == TransferDialogMode::Import => {
                        dlg.import_mode = match dlg.import_mode {
                            ImportMode::Replace => ImportMode::Merge,
                            ImportMode::Merge => ImportMode::Replace,
                        };
                        dlg.error = None;
                    }
                    _ => {}
                }
            }
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            let selected = if let ActiveDialog::ImportExport(ref dlg) = app.dialogs.active {
                dlg.selected_row
            } else {
                return;
            };
            match selected {
                0 => handle_import_export_key(app, KeyCode::Right),
                1 => handle_import_export_key(app, KeyCode::Right),
                2 => {
                    if let ActiveDialog::ImportExport(ref dlg) = app.dialogs.active {
                        app.text_buffer = dlg.path_input.clone();
                        app.text_capture = TextCapture::DialogPath;
                    }
                }
                3 => {
                    execute_import_export(app);
                }
                _ => app.dialogs.close(),
            }
        }
        _ => {}
    }
}

fn handle_corrupt_overwrite_key(app: &mut WorkbenchApp, code: KeyCode) {
    match code {
        KeyCode::Esc | KeyCode::Char('c') => app.dialogs.close(),
        KeyCode::Left | KeyCode::Up | KeyCode::Char('h' | 'k') => {
            if let ActiveDialog::CorruptOverwrite(ref mut dlg) = app.dialogs.active {
                dlg.selected_action = dlg.selected_action.saturating_sub(1);
            }
        }
        KeyCode::Right | KeyCode::Down | KeyCode::Char('l' | 'j') | KeyCode::Tab => {
            if let ActiveDialog::CorruptOverwrite(ref mut dlg) = app.dialogs.active {
                dlg.selected_action = (dlg.selected_action + 1) % 3;
            }
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            let idx = if let ActiveDialog::CorruptOverwrite(ref dlg) = app.dialogs.active {
                dlg.selected_action
            } else {
                2
            };
            activate_corrupt_overwrite_action(app, idx);
        }
        _ => {}
    }
}

fn activate_corrupt_overwrite_action(app: &mut WorkbenchApp, action: usize) {
    match action {
        0 => {
            let ActiveDialog::CorruptOverwrite(mut dlg) = std::mem::take(&mut app.dialogs.active)
            else {
                return;
            };
            let target = app
                .config_path
                .clone()
                .unwrap_or_else(|| dlg.diagnostic.path.clone());
            match save_config(
                &target,
                &app.config,
                SaveOptions {
                    allow_overwrite_corrupt: true,
                },
            ) {
                Ok(outcome) => {
                    app.mark_saved();
                    app.config_status = ConfigStatus::Healthy;
                    app.status_message = Some(match outcome.backup_path {
                        Some(bak) => format!(
                            "Backed up corrupt config to {} and saved {}",
                            bak.display(),
                            outcome.path.display()
                        ),
                        None => format!("Saved config to {}", outcome.path.display()),
                    });
                    if dlg.quit_after_save {
                        app.should_quit = true;
                    }
                }
                Err(err) => {
                    dlg.error = Some(err.to_string());
                    app.dialogs.active = ActiveDialog::CorruptOverwrite(dlg);
                }
            }
        }
        1 => {
            open_import_export_dialog(app, TransferDialogMode::Export);
        }
        _ => {
            app.dialogs.close();
        }
    }
}

fn handle_quit_guard_key(app: &mut WorkbenchApp, code: KeyCode) {
    match code {
        KeyCode::Esc | KeyCode::Char('c') => app.dialogs.close(),
        KeyCode::Char('s') => activate_quit_guard_action(app, 0),
        KeyCode::Char('d') => activate_quit_guard_action(app, 1),
        KeyCode::Left | KeyCode::Up | KeyCode::Char('h' | 'k') => {
            if let ActiveDialog::QuitGuard(ref mut dlg) = app.dialogs.active {
                dlg.selected_action = dlg.selected_action.saturating_sub(1);
            }
        }
        KeyCode::Right | KeyCode::Down | KeyCode::Char('l' | 'j') | KeyCode::Tab => {
            if let ActiveDialog::QuitGuard(ref mut dlg) = app.dialogs.active {
                dlg.selected_action = (dlg.selected_action + 1) % 3;
            }
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            let idx = if let ActiveDialog::QuitGuard(ref dlg) = app.dialogs.active {
                dlg.selected_action
            } else {
                2
            };
            activate_quit_guard_action(app, idx);
        }
        _ => {}
    }
}

fn activate_quit_guard_action(app: &mut WorkbenchApp, action: usize) {
    match action {
        0 => {
            app.dialogs.close();
            app.try_save_config(true);
        }
        1 => {
            app.dialogs.close();
            app.should_quit = true;
        }
        _ => {
            app.dialogs.close();
        }
    }
}

fn handle_host_force_key(app: &mut WorkbenchApp, code: KeyCode) {
    match code {
        KeyCode::Esc => app.dialogs.close(),
        KeyCode::Left | KeyCode::Right | KeyCode::Char('h' | 'l') | KeyCode::Tab => {
            if let ActiveDialog::HostForceOverwrite(ref mut dlg) = app.dialogs.active {
                dlg.selected_action = 1 - dlg.selected_action.min(1);
            }
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            let idx = if let ActiveDialog::HostForceOverwrite(ref dlg) = app.dialogs.active {
                dlg.selected_action
            } else {
                1
            };
            activate_host_force_action(app, idx);
        }
        _ => {}
    }
}

fn activate_host_force_action(app: &mut WorkbenchApp, action: usize) {
    if action != 0 {
        app.dialogs.close();
        return;
    }
    let ActiveDialog::HostForceOverwrite(dlg) = std::mem::take(&mut app.dialogs.active) else {
        return;
    };
    let _ = match dlg.action {
        HostConflictAction::Install => install_host_hook(app, dlg.hook, true),
        HostConflictAction::Uninstall => uninstall_host_hook(app, dlg.hook, true, false),
    };
}

fn handle_help_key(app: &mut WorkbenchApp, code: KeyCode) {
    match code {
        KeyCode::Esc | KeyCode::Char('?') | KeyCode::Enter | KeyCode::Char(' ') => {
            app.dialogs.close();
        }
        KeyCode::Up | KeyCode::Char('k') => {
            if let ActiveDialog::Help(ref mut dlg) = app.dialogs.active {
                dlg.scroll_offset = dlg.scroll_offset.saturating_sub(1);
            }
        }
        KeyCode::Down | KeyCode::Char('j') => {
            if let ActiveDialog::Help(ref mut dlg) = app.dialogs.active {
                let max_scroll = dlg
                    .last_row_count
                    .saturating_sub(dlg.last_visible_rows.max(1));
                dlg.scroll_offset = (dlg.scroll_offset + 1).min(max_scroll);
            }
        }
        _ => {}
    }
}

/// Handles mouse clicks and scroll wheel while a modal in `app.dialogs.active` is open.
pub fn handle_dialog_click(app: &mut WorkbenchApp, col: u16, row: u16) -> bool {
    match app.dialogs.active.clone() {
        ActiveDialog::None => false,
        ActiveDialog::ThemeExport(_) => handle_theme_export_click(app, col, row),
        ActiveDialog::ThemeImport(_) => handle_theme_import_click(app, col, row),
        ActiveDialog::ImportExport(dlg) => {
            if rect_contains(dlg.close_button_rect, col, row) {
                app.dialogs.close();
                return true;
            }
            if !rect_contains(dlg.window_rect, col, row) {
                return true;
            }
            if dlg.pending_safety_confirmation.is_some() {
                if rect_contains(dlg.confirm_button_rect, col, row) {
                    confirm_pending_import(app);
                    return true;
                }
                if rect_contains(dlg.cancel_button_rect, col, row) {
                    if let ActiveDialog::ImportExport(ref mut d) = app.dialogs.active {
                        d.pending_safety_confirmation = None;
                    }
                    return true;
                }
                return true;
            }
            if let Some((idx, _)) = dlg
                .row_rects
                .iter()
                .find(|(_, r)| rect_contains(*r, col, row))
            {
                if let ActiveDialog::ImportExport(ref mut d) = app.dialogs.active {
                    d.selected_row = *idx;
                }
                handle_import_export_key(app, KeyCode::Enter);
            }
            true
        }
        ActiveDialog::CorruptOverwrite(dlg) => {
            if rect_contains(dlg.close_button_rect, col, row) {
                app.dialogs.close();
                return true;
            }
            for (idx, rect) in dlg.action_rects.iter().enumerate() {
                if rect_contains(*rect, col, row) {
                    activate_corrupt_overwrite_action(app, idx);
                    return true;
                }
            }
            true
        }
        ActiveDialog::QuitGuard(dlg) => {
            if rect_contains(dlg.close_button_rect, col, row) {
                app.dialogs.close();
                return true;
            }
            for (idx, rect) in dlg.action_rects.iter().enumerate() {
                if rect_contains(*rect, col, row) {
                    activate_quit_guard_action(app, idx);
                    return true;
                }
            }
            true
        }
        ActiveDialog::HostForceOverwrite(dlg) => {
            if rect_contains(dlg.close_button_rect, col, row) {
                app.dialogs.close();
                return true;
            }
            for (idx, rect) in dlg.action_rects.iter().enumerate() {
                if rect_contains(*rect, col, row) {
                    activate_host_force_action(app, idx);
                    return true;
                }
            }
            true
        }
        ActiveDialog::Help(dlg) => {
            if rect_contains(dlg.close_button_rect, col, row)
                || rect_contains(dlg.close_action_rect, col, row)
            {
                app.dialogs.close();
            }
            true
        }
    }
}

/// Handles mouse scroll wheel inside the active dialog.
pub fn handle_dialog_scroll(app: &mut WorkbenchApp, delta: isize) {
    match app.dialogs.active {
        ActiveDialog::ThemeExport(_) | ActiveDialog::ThemeImport(_) => {
            handle_theme_dialog_scroll(app, delta);
        }
        ActiveDialog::ImportExport(ref mut dlg) => {
            if let Some(ref mut pending) = dlg.pending_safety_confirmation {
                let max_scroll = pending.result.safety_warnings.len().saturating_sub(1);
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
        ActiveDialog::Help(ref mut dlg) => {
            let max_scroll = dlg
                .last_row_count
                .saturating_sub(dlg.last_visible_rows.max(1));
            if delta > 0 {
                dlg.scroll_offset = dlg
                    .scroll_offset
                    .saturating_add(delta.unsigned_abs())
                    .min(max_scroll);
            } else if delta < 0 {
                dlg.scroll_offset = dlg.scroll_offset.saturating_sub(delta.unsigned_abs());
            }
        }
        _ => {}
    }
}

/// Renders the highest-priority open dialog modal inside `bounds`.
pub fn render_active_dialog(frame: &mut Frame<'_>, app: &mut WorkbenchApp, bounds: Rect) {
    if bounds.width < 16 || bounds.height < 6 {
        return;
    }

    match app.dialogs.active {
        ActiveDialog::None => {}
        ActiveDialog::ImportExport(_) => render_import_export_dialog(frame, app, bounds),
        ActiveDialog::ThemeExport(_) => render_theme_export_dialog(frame, app, bounds),
        ActiveDialog::ThemeImport(_) => render_theme_import_dialog(frame, app, bounds),
        ActiveDialog::CorruptOverwrite(_) => render_corrupt_overwrite_dialog(frame, app, bounds),
        ActiveDialog::QuitGuard(_) => render_quit_guard_dialog(frame, app, bounds),
        ActiveDialog::Help(_) => render_help_dialog(frame, app, bounds),
        ActiveDialog::HostForceOverwrite(_) => render_host_force_dialog(frame, app, bounds),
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

fn render_import_export_dialog(frame: &mut Frame<'_>, app: &mut WorkbenchApp, bounds: Rect) {
    let is_typing_path = app.text_capture == TextCapture::DialogPath;
    let typed_buf = app.text_buffer.clone();
    let icons = app.icons();
    let ActiveDialog::ImportExport(ref mut dlg) = app.dialogs.active else {
        return;
    };
    dlg.row_rects.clear();
    dlg.confirm_button_rect = Rect::default();
    dlg.cancel_button_rect = Rect::default();

    let desired_h = if dlg.pending_safety_confirmation.is_some() {
        16
    } else {
        11
    };
    let window_rect = centered_modal_rect(bounds, 78, desired_h);
    dlg.window_rect = window_rect;
    frame.render_widget(Clear, window_rect);

    let title = if dlg.pending_safety_confirmation.is_some() {
        if window_rect.width >= 60 {
            " Import Safety Confirmation (v2 custom_command) "
        } else {
            " Import Safety Confirmation "
        }
    } else if window_rect.width >= 46 {
        " Import / Export Portable JSON "
    } else {
        " Portable JSON "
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
        let warnings = &pending.result.safety_warnings;
        let warn_header = format!(
            "WARNING: {} v2 custom_command entry(s) detected. Review before applying:",
            warnings.len()
        );
        frame.render_widget(
            Paragraph::new(Span::styled(
                warn_header,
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
            frame.render_widget(
                Paragraph::new(Span::styled(
                    format!("- {}: {} ({})", w.location, w.summary, w.widget_type),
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
        let confirm_label = "\u{2713} Confirm & Apply";
        let cancel_label = "Cancel";
        let confirm_w = u16::try_from(display_width_plain(confirm_label).saturating_add(4))
            .unwrap_or(21)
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

        let confirm_line = render_modal_button_line(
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
            let cancel_line = render_modal_button_line(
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
    let row_mode_line = {
        let is_export = dlg.mode == TransferDialogMode::Export;
        let (exp_fg, exp_bg) = if is_export {
            (Color::Black, Color::Cyan)
        } else {
            (Color::Gray, Color::Reset)
        };
        let (imp_fg, imp_bg) = if !is_export {
            (Color::Black, Color::Cyan)
        } else {
            (Color::Gray, Color::Reset)
        };
        let mut control_spans = soft_pill_spans_on_bg(
            "Export",
            exp_fg,
            exp_bg,
            is_export,
            is_export,
            sel0.then_some(Color::DarkGray),
            icons,
        );
        control_spans.push(Span::raw(" "));
        control_spans.extend(soft_pill_spans_on_bg(
            "Import",
            imp_fg,
            imp_bg,
            !is_export,
            !is_export,
            sel0.then_some(Color::DarkGray),
            icons,
        ));
        split_form_row_line(
            icons.row_prefix(sel0),
            "Mode",
            key_style,
            control_spans,
            inner.width,
            sel0,
            icons,
        )
        .0
    };

    let sel1 = dlg.selected_row == 1;
    let row_strategy_line = {
        let control_spans = match dlg.mode {
            TransferDialogMode::Export => vec![Span::styled(
                "(n/a for Export)",
                Style::default().fg(Color::DarkGray),
            )],
            TransferDialogMode::Import => {
                let is_replace = dlg.import_mode == ImportMode::Replace;
                let (rep_fg, rep_bg) = if is_replace {
                    (Color::Black, Color::Cyan)
                } else {
                    (Color::Gray, Color::Reset)
                };
                let (mrg_fg, mrg_bg) = if !is_replace {
                    (Color::Black, Color::Cyan)
                } else {
                    (Color::Gray, Color::Reset)
                };
                let mut spans = soft_pill_spans_on_bg(
                    "Replace",
                    rep_fg,
                    rep_bg,
                    is_replace,
                    is_replace,
                    sel1.then_some(Color::DarkGray),
                    icons,
                );
                spans.push(Span::raw(" "));
                spans.extend(soft_pill_spans_on_bg(
                    "Merge (RFC 7396)",
                    mrg_fg,
                    mrg_bg,
                    !is_replace,
                    !is_replace,
                    sel1.then_some(Color::DarkGray),
                    icons,
                ));
                spans
            }
        };
        split_form_row_line(
            icons.row_prefix(sel1),
            "Import Mode",
            key_style,
            control_spans,
            inner.width,
            sel1,
            icons,
        )
        .0
    };

    let sel2 = dlg.selected_row == 2;
    let row_path_line = {
        let control_span = if is_typing_path {
            Span::styled(
                format!("{typed_buf}_"),
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )
        } else if dlg.path_input.is_empty() {
            Span::styled(
                "(press Enter to type path)",
                Style::default().fg(Color::DarkGray),
            )
        } else {
            Span::styled(
                dlg.path_input.clone(),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            )
        };
        split_form_row_line(
            icons.row_prefix(sel2),
            "File Path",
            key_style,
            vec![control_span],
            inner.width,
            sel2,
            icons,
        )
        .0
    };

    let action_name = match dlg.mode {
        TransferDialogMode::Export => "Export",
        TransferDialogMode::Import => "Import",
    };
    let sel3 = dlg.selected_row == 3;
    let (action_line, action_w) = if sel3 {
        let w = soft_pill_width(action_name, true, icons).min(inner.width);
        (
            Line::from(selected_action_pill_spans(
                action_name,
                Color::Black,
                Color::Cyan,
                None,
                icons,
            )),
            w,
        )
    } else {
        let span = action_pill_span(action_name, Color::Green, true);
        let w = u16::try_from(display_width_plain(span.content.as_ref()))
            .unwrap_or(10)
            .min(inner.width);
        (Line::from(span), w)
    };
    let sel4 = dlg.selected_row == 4;
    let (cancel_line, cancel_w) = if sel4 {
        let w = soft_pill_width("Cancel", true, icons).min(inner.width);
        (
            Line::from(selected_action_pill_spans(
                "Cancel",
                Color::Black,
                Color::Cyan,
                None,
                icons,
            )),
            w,
        )
    } else {
        let span = action_pill_span("Cancel", Color::White, false);
        let w = u16::try_from(display_width_plain(span.content.as_ref()))
            .unwrap_or(10)
            .min(inner.width);
        (Line::from(span), w)
    };

    let rows: [(Line<'static>, u16); 5] = [
        (row_mode_line, inner.width),
        (row_strategy_line, inner.width),
        (row_path_line, inner.width),
        (action_line, action_w),
        (cancel_line, cancel_w),
    ];

    for (idx, (line, hit_w)) in rows.into_iter().enumerate() {
        let row_y = inner.y.saturating_add(u16::try_from(idx).unwrap_or(0));
        if row_y >= inner.bottom() {
            break;
        }
        let rect = Rect {
            x: inner.x,
            y: row_y,
            width: hit_w,
            height: 1,
        };
        let render_rect = Rect {
            x: inner.x,
            y: row_y,
            width: inner.width,
            height: 1,
        };
        dlg.row_rects.push((idx, rect));
        let selected = idx == dlg.selected_row;
        if selected && idx < 3 {
            frame.render_widget(
                Paragraph::new(selected_row_line(line, render_rect.width, icons)),
                render_rect,
            );
        } else {
            frame.render_widget(Paragraph::new(line), render_rect);
        }
    }

    if let Some(ref err) = dlg.error {
        let err_y = inner.y.saturating_add(6);
        if err_y < inner.bottom() {
            frame.render_widget(
                Paragraph::new(Span::styled(
                    format!("Error: {err}"),
                    Style::default().fg(Color::LightRed),
                )),
                Rect {
                    x: inner.x,
                    y: err_y,
                    width: inner.width,
                    height: inner.bottom().saturating_sub(err_y),
                },
            );
        }
    }
}

fn render_corrupt_overwrite_dialog(frame: &mut Frame<'_>, app: &mut WorkbenchApp, bounds: Rect) {
    let icons = app.icons();
    let ActiveDialog::CorruptOverwrite(ref mut dlg) = app.dialogs.active else {
        return;
    };
    let window_rect = centered_modal_rect(bounds, 78, 10);
    dlg.window_rect = window_rect;
    frame.render_widget(Clear, window_rect);

    let block = rounded_block(
        " F8 Corrupt Config Overwrite Confirmation ",
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    );
    let inner = block.inner(window_rect);
    frame.render_widget(block, window_rect);
    dlg.close_button_rect = render_close_button(frame, window_rect);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let info_h = inner.height.saturating_sub(2);
    let mut info_lines = vec![
        Line::from(format!("Path: {}", dlg.diagnostic.path.display())),
        Line::from(format!("Problem: {}", dlg.diagnostic.message)),
        Line::from("Saving will copy the existing file to .corrupt.<timestamp>.bak first."),
    ];
    if let Some(ref err) = dlg.error {
        info_lines.push(Line::from(Span::styled(
            format!("Error: {err}"),
            Style::default().fg(Color::LightRed),
        )));
    }
    frame.render_widget(
        Paragraph::new(info_lines).wrap(Wrap { trim: false }),
        Rect {
            x: inner.x,
            y: inner.y,
            width: inner.width,
            height: info_h,
        },
    );

    let labels = [
        "Backup to .corrupt.*.bak & Save",
        "Export Copy Instead",
        "Cancel",
    ];
    let btn_y = inner.bottom().saturating_sub(1);
    render_action_buttons_row(
        frame,
        Rect {
            x: inner.x,
            y: btn_y,
            width: inner.width,
            height: 1,
        },
        &labels,
        dlg.selected_action,
        icons,
        &mut dlg.action_rects,
    );
}

fn render_quit_guard_dialog(frame: &mut Frame<'_>, app: &mut WorkbenchApp, bounds: Rect) {
    let icons = app.icons();
    let ActiveDialog::QuitGuard(ref mut dlg) = app.dialogs.active else {
        return;
    };
    let window_rect = centered_modal_rect(bounds, 62, 7);
    dlg.window_rect = window_rect;
    frame.render_widget(Clear, window_rect);

    let block = rounded_block(
        " Unsaved Changes ",
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    );
    let inner = block.inner(window_rect);
    frame.render_widget(block, window_rect);
    dlg.close_button_rect = render_close_button(frame, window_rect);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    frame.render_widget(
        Paragraph::new("You have unsaved configuration changes. Save before quitting?")
            .wrap(Wrap { trim: false }),
        Rect {
            x: inner.x,
            y: inner.y,
            width: inner.width,
            height: inner.height.saturating_sub(2),
        },
    );

    let labels = ["Save & Quit", "Discard & Quit", "Cancel"];
    let btn_y = inner.bottom().saturating_sub(1);
    render_action_buttons_row(
        frame,
        Rect {
            x: inner.x,
            y: btn_y,
            width: inner.width,
            height: 1,
        },
        &labels,
        dlg.selected_action,
        icons,
        &mut dlg.action_rects,
    );
}

fn render_host_force_dialog(frame: &mut Frame<'_>, app: &mut WorkbenchApp, bounds: Rect) {
    let icons = app.icons();
    let ActiveDialog::HostForceOverwrite(ref mut dlg) = app.dialogs.active else {
        return;
    };
    let window_rect = centered_modal_rect(bounds, 72, 8);
    dlg.window_rect = window_rect;
    frame.render_widget(Clear, window_rect);

    let block = rounded_block(
        " External Hook Conflict ",
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    );
    let inner = block.inner(window_rect);
    frame.render_widget(block, window_rect);
    dlg.close_button_rect = render_close_button(frame, window_rect);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let action_desc = match dlg.action {
        HostConflictAction::Install => {
            "Confirming will snapshot the existing hook to sidecar before overwriting."
        }
        HostConflictAction::Uninstall => "Confirming will remove the external hook entry.",
    };
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(format!(
                "Hook '{}' conflict: {}",
                dlg.hook.settings_key(),
                dlg.conflict_summary
            )),
            Line::from(action_desc),
        ])
        .wrap(Wrap { trim: false }),
        Rect {
            x: inner.x,
            y: inner.y,
            width: inner.width,
            height: inner.height.saturating_sub(2),
        },
    );

    let primary = match dlg.action {
        HostConflictAction::Install => "Force Overwrite & Backup Previous",
        HostConflictAction::Uninstall => "Force Remove",
    };
    let labels = [primary, "Cancel"];
    let btn_y = inner.bottom().saturating_sub(1);
    render_action_buttons_row(
        frame,
        Rect {
            x: inner.x,
            y: btn_y,
            width: inner.width,
            height: 1,
        },
        &labels,
        dlg.selected_action,
        icons,
        &mut dlg.action_rects,
    );
}

fn render_help_dialog(frame: &mut Frame<'_>, app: &mut WorkbenchApp, bounds: Rect) {
    let icons = app.icons();
    let ActiveDialog::Help(ref mut dlg) = app.dialogs.active else {
        return;
    };
    let help_lines = [
        "Mouse Controls:",
        "  - Click Gallery tile or Bar/Title widget to Activate, then hover & click to Place/Swap",
        "  - Property Inspector clicks stay inside 3 Inspector without triggering Place/Swap",
        "  - Opt-in Drag-and-Drop is available in Settings (may be flaky in tmux/SSH)",
        "Keyboard Navigation:",
        "  - 1-4: Focus Top Strip / Main Pane / Inspector / Bottom Bar",
        "  - hjkl / Arrows: Navigate tiles, rows, bars, or adjust values",
        "  - Tab / BackTab: Cycle tabs (Status Line, Window Title, Themes, Host: agy)",
        "  - / : Search widgets in Gallery · Space: Activate · [ / ]: Reorder widgets",
        "  - + / - / c / x: Add, remove, clone, or clear status bar lines",
        "Global Shortcuts:",
        "  - Ctrl+S: Safe save · Ctrl+Z / Ctrl+Y: Undo / Redo · v: Toggle Ref Preview",
        "  - F4: Themes · F6 / I / E: Import / Export · F7: Host: agy · F8: Corrupt recovery",
        "  - Themes: f / F: Filter · h/l/s: Scope · b: Theme BG · y / p: Export / Import",
        "  - , : Settings · m / M: Cycle mock scenario · ? : Toggle Help · q: Quit",
    ];

    dlg.last_row_count = help_lines.len();
    let window_rect = centered_modal_rect(bounds, 88, 19);
    dlg.window_rect = window_rect;
    frame.render_widget(Clear, window_rect);

    let block = rounded_block(
        " Workbench Help (?) ",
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

    let vis = usize::from(inner.height.saturating_sub(1)).max(1);
    dlg.last_visible_rows = vis;
    let max_scroll = help_lines.len().saturating_sub(vis);
    dlg.scroll_offset = dlg.scroll_offset.min(max_scroll);

    for (offset, text) in help_lines
        .iter()
        .skip(dlg.scroll_offset)
        .take(vis)
        .enumerate()
    {
        frame.render_widget(
            Paragraph::new(Span::styled(*text, Style::default().fg(Color::White))),
            Rect {
                x: inner.x,
                y: inner.y.saturating_add(u16::try_from(offset).unwrap_or(0)),
                width: inner.width,
                height: 1,
            },
        );
    }

    let close_label = "\u{00d7} Close";
    let close_w = soft_pill_width(close_label, true, icons).min(inner.width);
    let close_rect = Rect {
        x: inner.x,
        y: inner.bottom().saturating_sub(1),
        width: close_w,
        height: 1,
    };
    dlg.close_action_rect = close_rect;
    let close_line = if close_w >= soft_pill_width(close_label, true, icons) {
        Line::from(selected_action_pill_spans(
            close_label,
            Color::Black,
            Color::Cyan,
            None,
            icons,
        ))
    } else {
        Line::from(Span::styled(
            close_label,
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ))
    };
    frame.render_widget(Paragraph::new(close_line), close_rect);
}

fn render_modal_button_line(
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

fn render_action_buttons_row<const N: usize>(
    frame: &mut Frame<'_>,
    row: Rect,
    labels: &[&str; N],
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
            let line = render_modal_button_line(
                label,
                idx == selected,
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use serde_json::json;

    use super::*;
    use crate::config::{Config, ConfigDiagnostic, ConfigDiagnosticKind, load_config};
    use crate::render::RenderOptions;
    use crate::tui::app::{CorruptOverwriteDialog, WorkbenchPrefs};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let id = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy-statusline-dialogs-{label}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn clean_app(path: Option<PathBuf>) -> WorkbenchApp {
        let mut cfg = Config::default();
        WorkbenchPrefs {
            welcome_dismissed: true,
            ..WorkbenchPrefs::default()
        }
        .write_to_config(&mut cfg);
        WorkbenchApp::new(cfg, path, ConfigStatus::Healthy, RenderOptions::default())
    }

    #[test]
    fn import_with_v2_custom_command_requires_safety_confirmation_before_mutating() {
        let dir = temp_dir("import-safety");
        let import_path = dir.join("v2_import.json");
        let payload = json!({
            "schemaVersion": 1,
            "lines": [{
                "widgets": [{
                    "type": "custom_command",
                    "options": { "command": "echo danger" }
                }]
            }]
        });
        fs::write(
            &import_path,
            serde_json::to_string_pretty(&payload).unwrap(),
        )
        .unwrap();

        let mut app = clean_app(None);
        let original = app.config.clone();
        open_import_export_dialog(&mut app, TransferDialogMode::Import);
        if let ActiveDialog::ImportExport(ref mut dlg) = app.dialogs.active {
            dlg.path_input = import_path.display().to_string();
        }

        // First execute flags safety warnings and leaves app.config untouched.
        assert!(!execute_import_export(&mut app));
        assert_eq!(app.config, original);
        assert!(matches!(
            app.dialogs.active,
            ActiveDialog::ImportExport(ref d) if d.pending_safety_confirmation.is_some()
        ));

        // Cancelling confirmation leaves app.config unchanged.
        handle_dialog_key(&mut app, KeyCode::Esc);
        assert_eq!(app.config, original);

        // Re-running and explicitly confirming applies imported config onto undo stack.
        assert!(!execute_import_export(&mut app));
        assert!(confirm_pending_import(&mut app));
        assert!(!app.dialogs.is_open());
        assert_eq!(app.config.lines[0].widgets[0].widget_type, "custom_command");
        assert!(app.undo());
        assert_eq!(app.config, original);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_config_save_requires_f8_confirmation_and_writes_backup_on_confirm() {
        let dir = temp_dir("f8-backup");
        let bad_path = dir.join("settings.json");
        let raw_bad = "{corrupt";
        fs::write(&bad_path, raw_bad).unwrap();

        let mut app = WorkbenchApp::new(
            Config::default(),
            Some(bad_path.clone()),
            ConfigStatus::Degraded(ConfigDiagnostic {
                path: bad_path.clone(),
                kind: ConfigDiagnosticKind::ParseError,
                message: "invalid JSON".to_owned(),
                requires_overwrite_confirmation: true,
                piped_badge: "[!CFG]",
            }),
            RenderOptions::default(),
        );

        assert!(!app.try_save_config(false));
        assert!(matches!(
            app.dialogs.active,
            ActiveDialog::CorruptOverwrite(_)
        ));
        assert_eq!(fs::read_to_string(&bad_path).unwrap(), raw_bad);

        // Confirm Backup & Save (action 0).
        activate_corrupt_overwrite_action(&mut app, 0);
        assert!(!app.dialogs.is_open());
        assert!(!app.config_status.is_degraded());
        assert!(!app.is_dirty());
        let loaded = load_config(&bad_path);
        assert_eq!(loaded.status, ConfigStatus::Healthy);

        let has_backup = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().contains(".corrupt."));
        assert!(has_backup);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dirty_quit_guard_save_chains_to_corrupt_overwrite_when_degraded() {
        let dir = temp_dir("quit-guard-degraded");
        let bad_path = dir.join("settings.json");
        fs::write(&bad_path, "{bad").unwrap();

        let mut app = WorkbenchApp::new(
            Config::default(),
            Some(bad_path.clone()),
            ConfigStatus::Degraded(ConfigDiagnostic {
                path: bad_path,
                kind: ConfigDiagnosticKind::ParseError,
                message: "bad json".to_owned(),
                requires_overwrite_confirmation: true,
                piped_badge: "[!CFG]",
            }),
            RenderOptions::default(),
        );
        app.add_line();
        assert!(app.is_dirty());

        open_quit_guard_dialog(&mut app);
        assert!(matches!(app.dialogs.active, ActiveDialog::QuitGuard(_)));

        // Choosing [Save & Quit] chains into CorruptOverwrite(quit_after_save: true).
        activate_quit_guard_action(&mut app, 0);
        assert!(!app.should_quit);
        assert!(matches!(
            app.dialogs.active,
            ActiveDialog::CorruptOverwrite(CorruptOverwriteDialog {
                quit_after_save: true,
                ..
            })
        ));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_merge_mode_preserves_unmodified_fields_local_and_requires_v2_confirmation() {
        let dir = temp_dir("import-merge");
        let patch_path = dir.join("merge_patch.json");
        let patch = json!({
            "schemaVersion": 1,
            "globals": { "global_bold": true },
            "title": { "separator": " :: " },
            "custom_commands": { "probe": { "command": "echo probe" } }
        });
        fs::write(&patch_path, serde_json::to_string_pretty(&patch).unwrap()).unwrap();

        let mut app = clean_app(None);
        app.config.globals.minimalist = true;
        app.mark_saved();
        let original = app.config.clone();

        open_import_export_dialog(&mut app, TransferDialogMode::Import);
        // Select ImportMode::Merge via row 1 + Right, then enter path on row 2.
        handle_dialog_key(&mut app, KeyCode::Up);
        handle_dialog_key(&mut app, KeyCode::Right);
        assert!(matches!(
            app.dialogs.active,
            ActiveDialog::ImportExport(ref d) if d.import_mode == ImportMode::Merge
        ));
        if let ActiveDialog::ImportExport(ref mut dlg) = app.dialogs.active {
            dlg.path_input = patch_path.display().to_string();
        }

        // First run triggers mandatory v2 custom_command confirmation without mutating config.
        assert!(!execute_import_export(&mut app));
        assert_eq!(app.config, original);
        assert!(matches!(
            app.dialogs.active,
            ActiveDialog::ImportExport(ref d) if d.pending_safety_confirmation.is_some()
        ));

        // Explicit confirmation applies RFC 7396 merge while preserving lines, minimalist, and _local.
        assert!(confirm_pending_import(&mut app));
        assert!(!app.dialogs.is_open());
        assert!(app.config.globals.global_bold);
        assert!(app.config.globals.minimalist);
        assert_eq!(app.config.title.separator.as_deref(), Some(" :: "));
        assert_eq!(app.config.lines, original.lines);
        assert!(app.prefs().welcome_dismissed);

        // Ctrl+Z undoes the merge cleanly.
        assert!(app.undo());
        assert_eq!(app.config, original);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn all_modal_dialogs_render_rounded_frames_soft_pills_and_aligned_hit_rects() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        use crate::host::HookKind;
        use crate::tui::app::HostForceOverwriteDialog;

        let render_and_assert_frame =
            |app: &mut WorkbenchApp| -> (ratatui::buffer::Buffer, Rect, Rect) {
                let backend = TestBackend::new(90, 24);
                let mut terminal = Terminal::new(backend).expect("create TestBackend");
                terminal
                    .draw(|frame| render_active_dialog(frame, app, frame.area()))
                    .expect("draw dialog");
                let buf = terminal.backend().buffer().clone();
                let (win, close) = match &app.dialogs.active {
                    ActiveDialog::ImportExport(d) => (d.window_rect, d.close_button_rect),
                    ActiveDialog::ThemeExport(d) => (d.window_rect, d.close_button_rect),
                    ActiveDialog::ThemeImport(d) => (d.window_rect, d.close_button_rect),
                    ActiveDialog::CorruptOverwrite(d) => (d.window_rect, d.close_button_rect),
                    ActiveDialog::QuitGuard(d) => (d.window_rect, d.close_button_rect),
                    ActiveDialog::HostForceOverwrite(d) => (d.window_rect, d.close_button_rect),
                    ActiveDialog::Help(d) => (d.window_rect, d.close_button_rect),
                    ActiveDialog::None => panic!("expected active dialog"),
                };
                assert_eq!(buf[(win.x, win.y)].symbol(), "╭");
                assert_eq!(buf[(win.right() - 1, win.y)].symbol(), "╮");
                assert_eq!(buf[(win.x, win.bottom() - 1)].symbol(), "╰");
                assert_eq!(buf[(win.right() - 1, win.bottom() - 1)].symbol(), "╯");
                let close_text: String = (close.x..close.right())
                    .map(|x| buf[(x, close.y)].symbol())
                    .collect();
                assert_eq!(close_text, "( × Close )");
                (buf, win, close)
            };

        let slice_rect = |buf: &ratatui::buffer::Buffer, rect: Rect| -> String {
            (rect.x..rect.right())
                .map(|x| buf[(x, rect.y)].symbol())
                .collect()
        };

        // 1. Import/Export
        let mut app = clean_app(None);
        open_import_export_dialog(&mut app, TransferDialogMode::Import);
        let (buf, _, _) = render_and_assert_frame(&mut app);
        let (action_rect, cancel_rect) = match &app.dialogs.active {
            ActiveDialog::ImportExport(d) => (d.row_rects[3].1, d.row_rects[4].1),
            _ => unreachable!(),
        };
        assert_eq!(slice_rect(&buf, action_rect), "( Import )");
        assert_eq!(slice_rect(&buf, cancel_rect), "( Cancel )");

        // 2. Corrupt Overwrite (F8) — selected button drops parens inside fixed slot
        app.dialogs.active = ActiveDialog::CorruptOverwrite(CorruptOverwriteDialog {
            diagnostic: ConfigDiagnostic {
                path: PathBuf::from("/tmp/bad.json"),
                kind: ConfigDiagnosticKind::ParseError,
                message: "invalid JSON".to_owned(),
                requires_overwrite_confirmation: true,
                piped_badge: "[!CFG]",
            },
            selected_action: 0,
            quit_after_save: false,
            error: None,
            window_rect: Rect::default(),
            close_button_rect: Rect::default(),
            action_rects: [Rect::default(); 3],
        });
        let (buf, _, _) = render_and_assert_frame(&mut app);
        let rects = match &app.dialogs.active {
            ActiveDialog::CorruptOverwrite(d) => d.action_rects,
            _ => unreachable!(),
        };
        assert_eq!(
            slice_rect(&buf, rects[0]),
            "  Backup to .corrupt.*.bak & Save  "
        );
        assert_eq!(slice_rect(&buf, rects[1]), "( Export Copy Instead )");
        assert_eq!(slice_rect(&buf, rects[2]), "( Cancel )");

        // 3. Unsaved Changes Quit Guard — verify fixed slot x-stability & NF ON rounded caps
        open_quit_guard_dialog(&mut app);
        let (buf, _, _) = render_and_assert_frame(&mut app);
        let rects_sel0 = match &app.dialogs.active {
            ActiveDialog::QuitGuard(d) => d.action_rects,
            _ => unreachable!(),
        };
        assert_eq!(slice_rect(&buf, rects_sel0[0]), "  Save & Quit  ");
        assert_eq!(slice_rect(&buf, rects_sel0[1]), "( Discard & Quit )");
        assert_eq!(slice_rect(&buf, rects_sel0[2]), "( Cancel )");

        // Move focus to Discard & Quit under NF ON -> sibling x-coords identical & tight caps rendered
        app.config.globals.nerd_font = crate::config::NerdFontMode::On;
        if let ActiveDialog::QuitGuard(ref mut d) = app.dialogs.active {
            d.selected_action = 1;
        }
        let (nf_buf, _, _) = render_and_assert_frame(&mut app);
        let rects_sel1 = match &app.dialogs.active {
            ActiveDialog::QuitGuard(d) => d.action_rects,
            _ => unreachable!(),
        };
        assert_eq!(
            rects_sel0, rects_sel1,
            "fixed slots must not shift horizontally"
        );
        assert_eq!(slice_rect(&nf_buf, rects_sel1[0]), "( Save & Quit )");
        assert_eq!(
            slice_rect(&nf_buf, rects_sel1[1]),
            " \u{e0b6}Discard & Quit\u{e0b4} "
        );
        assert_eq!(slice_rect(&nf_buf, rects_sel1[2]), "( Cancel )");
        app.config.globals.nerd_font = crate::config::NerdFontMode::Off;

        // 4. Host Force Overwrite
        app.dialogs.active = ActiveDialog::HostForceOverwrite(HostForceOverwriteDialog {
            hook: HookKind::StatusLine,
            conflict_summary: "custom command".to_owned(),
            action: HostConflictAction::Install,
            selected_action: 1,
            error: None,
            window_rect: Rect::default(),
            close_button_rect: Rect::default(),
            action_rects: [Rect::default(); 2],
        });
        let (buf, _, _) = render_and_assert_frame(&mut app);
        let rects = match &app.dialogs.active {
            ActiveDialog::HostForceOverwrite(d) => d.action_rects,
            _ => unreachable!(),
        };
        assert_eq!(
            slice_rect(&buf, rects[0]),
            "( Force Overwrite & Backup Previous )"
        );
        assert_eq!(slice_rect(&buf, rects[1]), "  Cancel  ");

        // 5. Help (?) — always-selected tight pill under OFF and NF ON
        open_help_dialog(&mut app);
        let (buf, _, _) = render_and_assert_frame(&mut app);
        let close_action = match &app.dialogs.active {
            ActiveDialog::Help(d) => d.close_action_rect,
            _ => unreachable!(),
        };
        assert_eq!(slice_rect(&buf, close_action), " × Close ");

        app.config.globals.nerd_font = crate::config::NerdFontMode::On;
        let (nf_help_buf, _, _) = render_and_assert_frame(&mut app);
        let nf_close_action = match &app.dialogs.active {
            ActiveDialog::Help(d) => d.close_action_rect,
            _ => unreachable!(),
        };
        assert_eq!(
            slice_rect(&nf_help_buf, nf_close_action),
            "\u{e0b6}\u{00d7} Close\u{e0b4}"
        );

        // 6. Import/Export under NF ON: right-capped selected row, tight-capped Mode pill, and tight-capped selected action row
        open_import_export_dialog(&mut app, TransferDialogMode::Import);
        if let ActiveDialog::ImportExport(ref mut d) = app.dialogs.active {
            d.selected_row = 0;
        }
        let (ie_buf, _, _) = render_and_assert_frame(&mut app);
        let mode_row_rect = match &app.dialogs.active {
            ActiveDialog::ImportExport(d) => d.row_rects[0].1,
            _ => unreachable!(),
        };
        assert_eq!(
            ie_buf[(mode_row_rect.right() - 1, mode_row_rect.y)].symbol(),
            "\u{e0b4}"
        );
        assert_eq!(
            ie_buf[(mode_row_rect.right() - 1, mode_row_rect.y)].fg,
            Color::DarkGray
        );
        assert_eq!(
            ie_buf[(mode_row_rect.right() - 1, mode_row_rect.y)].bg,
            Color::Reset
        );
        let mode_row_text = slice_rect(&ie_buf, mode_row_rect);
        assert!(mode_row_text.contains("\u{e0b6}Import\u{e0b4}"));
        assert!(!mode_row_text.contains("Mode:"));

        if let ActiveDialog::ImportExport(ref mut d) = app.dialogs.active {
            d.selected_row = 3;
        }
        let (ie_act_buf, _, _) = render_and_assert_frame(&mut app);
        let ie_act_rect = match &app.dialogs.active {
            ActiveDialog::ImportExport(d) => d.row_rects[3].1,
            _ => unreachable!(),
        };
        assert_eq!(
            slice_rect(&ie_act_buf, ie_act_rect),
            "\u{e0b6}Import\u{e0b4}"
        );
    }
}
