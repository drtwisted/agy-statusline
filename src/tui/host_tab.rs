//! `[Host: agy]` tab (`F7`) backed by Wave 4 hook lifecycle and doctor diagnostics.

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use crate::host::{
    CommandFormatError, CommandFormatOptions, CommandStrategy, DiagnosticSeverity, HookError,
    HookKind, HookState, InstallHookRequest, StatusLineOptions, StatusLinePatch,
    UninstallHookRequest, configure_status_line, diagnose_host, diagnostic_codes,
    format_hook_command, inspect_hooks, install_hook, toggle_hook, uninstall_hook,
};
use crate::tui::app::{ActiveDialog, HostConflictAction, HostForceOverwriteDialog, WorkbenchApp};
use crate::tui::interaction::rect_contains;
use crate::tui::style::{
    action_button_slot_spans, section_divider_line, selected_row_line, semantic_switch_spans,
    split_form_row_line, stepper_text,
};
use crate::tui::welcome::format_hook_command_with_fallback;

/// Single row inside the `[Host: agy]` management pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostTabRow {
    /// Non-interactive section heading.
    SectionHeader(&'static str),
    /// Summary of `statusLine` hook state.
    StatusLineSummary,
    /// Install or update `statusLine` hook button.
    StatusLineInstall,
    /// Toggle `enabled` on an owned `statusLine` hook.
    StatusLineToggleEnabled,
    /// Adjust `statusLine.padding` (`- N +`).
    StatusLinePadding,
    /// Toggle `statusLine.stack_with_default`.
    StatusLineStackWithDefault,
    /// Uninstall `statusLine` hook.
    StatusLineUninstall,
    /// Uninstall `statusLine` and restore displaced snapshot from sidecar.
    StatusLineRestorePrevious,
    /// Summary of `title` hook state.
    TitleSummary,
    /// Install or update `title` hook button.
    TitleInstall,
    /// Toggle `enabled` on an owned `title` hook.
    TitleToggleEnabled,
    /// Uninstall `title` hook.
    TitleUninstall,
    /// Uninstall `title` and restore displaced snapshot from sidecar.
    TitleRestorePrevious,
    /// Re-run `inspect_hooks` and `diagnose_host`.
    RefreshDoctor,
    /// Single diagnostic line from `HostReport::diagnostics`.
    DiagnosticItem(usize),
}

impl HostTabRow {
    /// Returns `true` when this row can receive focus or activation.
    #[must_use]
    pub const fn is_interactive(&self) -> bool {
        !matches!(
            self,
            Self::SectionHeader(_) | Self::StatusLineSummary | Self::TitleSummary
        )
    }
}

/// Builds the ordered row list for `[Host: agy]` based on current inspection and report.
#[must_use]
pub fn build_host_tab_rows(app: &WorkbenchApp) -> Vec<HostTabRow> {
    let mut rows = vec![
        HostTabRow::SectionHeader("statusLine Hook"),
        HostTabRow::StatusLineSummary,
        HostTabRow::StatusLineInstall,
        HostTabRow::StatusLineToggleEnabled,
        HostTabRow::StatusLinePadding,
        HostTabRow::StatusLineStackWithDefault,
        HostTabRow::StatusLineUninstall,
        HostTabRow::StatusLineRestorePrevious,
        HostTabRow::SectionHeader("title Hook"),
        HostTabRow::TitleSummary,
        HostTabRow::TitleInstall,
        HostTabRow::TitleToggleEnabled,
        HostTabRow::TitleUninstall,
        HostTabRow::TitleRestorePrevious,
        HostTabRow::SectionHeader("Doctor Diagnostics"),
        HostTabRow::RefreshDoctor,
    ];
    if let Some(ref report) = app.host_tab.report {
        for idx in 0..report.diagnostics.len() {
            rows.push(HostTabRow::DiagnosticItem(idx));
        }
    }
    rows
}

/// Refreshes `HostHooksInspection`, `HostReport`, and draft `statusLine` options from disk.
pub fn refresh_host_tab(app: &mut WorkbenchApp) {
    let (Some(settings_path), Some(sidecar_path)) =
        (app.host_settings_path.clone(), app.sidecar_path.clone())
    else {
        app.host_tab.inspection = None;
        app.host_tab.report = None;
        app.host_tab.last_error =
            Some("Host settings path or sidecar path could not be resolved.".to_owned());
        return;
    };

    match inspect_hooks(&settings_path, &sidecar_path) {
        Ok(insp) => {
            if let HookState::Installed(ref h) | HookState::InstalledDisabled(ref h) =
                insp.status_line.state
            {
                app.host_tab.padding_draft = h.padding.unwrap_or(0);
                app.host_tab.stack_with_default_draft = h.stack_with_default.unwrap_or(false);
            }
            app.host_tab.inspection = Some(insp);
            app.host_tab.last_error = None;
        }
        Err(err) => {
            app.host_tab.inspection = None;
            app.host_tab.last_error = Some(err.to_string());
        }
    }

    app.host_tab.report = Some(diagnose_host(
        &settings_path,
        &sidecar_path,
        &app.command_env,
    ));
}

/// Returns `true` when the latest doctor report detected `hook.command_stale` on `hook`.
#[must_use]
pub fn hook_is_stale(app: &WorkbenchApp, hook: HookKind) -> bool {
    app.host_tab.report.as_ref().is_some_and(|report| {
        report.diagnostics.iter().any(|diag| {
            diag.code == diagnostic_codes::HOOK_COMMAND_STALE && diag.hook == Some(hook)
        })
    })
}

/// Formats the hook command used when installing or refreshing `hook` from `[Host: agy]`.
///
/// When `hook` is currently flagged as `hook.command_stale` and `current_exe` is known, forces
/// `CommandStrategy::AbsolutePath(current_exe)` so refreshing bypasses any stale `PATH` binary.
pub fn format_host_tab_hook_command(
    app: &WorkbenchApp,
    hook: HookKind,
) -> Result<String, CommandFormatError> {
    if hook_is_stale(app, hook)
        && let Some(ref cur) = app.command_env.current_exe
    {
        let opts = CommandFormatOptions {
            strategy: CommandStrategy::AbsolutePath(cur.clone()),
            config_path: app.cli_config_override.clone(),
        };
        return format_hook_command(hook, &opts, &app.command_env);
    }
    format_hook_command_with_fallback(hook, app.cli_config_override.as_deref(), &app.command_env)
}

/// Installs or updates `hook` in Antigravity CLI `settings.json` via Wave 4 [`install_hook`].
pub fn install_host_hook(app: &mut WorkbenchApp, hook: HookKind, force: bool) -> bool {
    let (Some(settings_path), Some(sidecar_path)) =
        (app.host_settings_path.clone(), app.sidecar_path.clone())
    else {
        app.host_tab.last_error = Some("Host settings path unavailable.".to_owned());
        return false;
    };

    let command = match format_host_tab_hook_command(app, hook) {
        Ok(cmd) => cmd,
        Err(err) => {
            app.host_tab.last_error = Some(err.to_string());
            return false;
        }
    };

    let request = match hook {
        HookKind::StatusLine => InstallHookRequest::status_line(
            command,
            Some(StatusLineOptions {
                enabled: true,
                padding: app.host_tab.padding_draft,
                stack_with_default: app.host_tab.stack_with_default_draft,
            }),
            force,
        ),
        HookKind::Title => InstallHookRequest::title(command, None, force),
    };

    match install_hook(&settings_path, &sidecar_path, request) {
        Ok(outcome) => {
            let msg = if outcome.displaced_snapshot_saved {
                format!(
                    "Installed {} hook (saved previous external hook to sidecar).",
                    hook.settings_key()
                )
            } else {
                format!("Installed {} hook.", hook.settings_key())
            };
            app.host_tab.last_outcome_msg = Some(msg.clone());
            app.host_tab.last_error = None;
            app.status_message = Some(msg);
            refresh_host_tab(app);
            app.refresh_welcome_hook_status();
            true
        }
        Err(HookError::ExternalCommandConflict { hook, reason }) if !force => {
            app.dialogs.active = ActiveDialog::HostForceOverwrite(HostForceOverwriteDialog {
                hook,
                conflict_summary: reason,
                action: HostConflictAction::Install,
                selected_action: 1,
                error: None,
                window_rect: Rect::default(),
                close_button_rect: Rect::default(),
                action_rects: [Rect::default(); 2],
            });
            false
        }
        Err(err) => {
            app.host_tab.last_error = Some(err.to_string());
            false
        }
    }
}

/// Uninstalls or restores `hook` via Wave 4 [`uninstall_hook`].
pub fn uninstall_host_hook(
    app: &mut WorkbenchApp,
    hook: HookKind,
    force: bool,
    restore_previous: bool,
) -> bool {
    let (Some(settings_path), Some(sidecar_path)) =
        (app.host_settings_path.clone(), app.sidecar_path.clone())
    else {
        app.host_tab.last_error = Some("Host settings path unavailable.".to_owned());
        return false;
    };

    let request = UninstallHookRequest {
        hook,
        force,
        restore_previous,
    };

    match uninstall_hook(&settings_path, &sidecar_path, request) {
        Ok(outcome) => {
            let msg = if outcome.restored_from_sidecar {
                format!(
                    "Uninstalled {} and restored previous hook from sidecar.",
                    hook.settings_key()
                )
            } else if outcome.changed {
                format!("Uninstalled {} hook.", hook.settings_key())
            } else {
                format!("{} hook is already uninstalled.", hook.settings_key())
            };
            app.host_tab.last_outcome_msg = Some(msg.clone());
            app.host_tab.last_error = None;
            app.status_message = Some(msg);
            refresh_host_tab(app);
            app.refresh_welcome_hook_status();
            true
        }
        Err(HookError::ExternalCommandConflict { hook, reason }) if !force => {
            app.dialogs.active = ActiveDialog::HostForceOverwrite(HostForceOverwriteDialog {
                hook,
                conflict_summary: reason,
                action: HostConflictAction::Uninstall,
                selected_action: 1,
                error: None,
                window_rect: Rect::default(),
                close_button_rect: Rect::default(),
                action_rects: [Rect::default(); 2],
            });
            false
        }
        Err(err) => {
            app.host_tab.last_error = Some(err.to_string());
            false
        }
    }
}

fn toggle_host_hook_enabled(app: &mut WorkbenchApp, hook: HookKind) -> bool {
    let Some(settings_path) = app.host_settings_path.clone() else {
        app.host_tab.last_error = Some("Host settings path unavailable.".to_owned());
        return false;
    };
    let current_enabled = app.host_tab.inspection.as_ref().and_then(|insp| {
        let slot = match hook {
            HookKind::StatusLine => &insp.status_line.state,
            HookKind::Title => &insp.title.state,
        };
        match slot {
            HookState::Installed(h) => Some(h.enabled),
            HookState::InstalledDisabled(h) => Some(h.enabled),
            _ => None,
        }
    });
    let Some(enabled) = current_enabled else {
        app.host_tab.last_error = Some(format!(
            "Install owned {} hook before toggling enabled state.",
            hook.settings_key()
        ));
        return false;
    };

    match toggle_hook(&settings_path, hook, !enabled) {
        Ok(_) => {
            let msg = format!(
                "Set {} enabled={}.",
                hook.settings_key(),
                if !enabled { "true" } else { "false" }
            );
            app.host_tab.last_outcome_msg = Some(msg.clone());
            app.host_tab.last_error = None;
            app.status_message = Some(msg);
            refresh_host_tab(app);
            app.refresh_welcome_hook_status();
            true
        }
        Err(err) => {
            app.host_tab.last_error = Some(err.to_string());
            false
        }
    }
}

fn adjust_status_line_padding(app: &mut WorkbenchApp, delta: i32) {
    let next = if delta < 0 {
        app.host_tab
            .padding_draft
            .saturating_sub(delta.unsigned_abs())
    } else {
        app.host_tab
            .padding_draft
            .saturating_add(delta as u32)
            .min(16)
    };
    app.host_tab.padding_draft = next;

    let is_owned = app.host_tab.inspection.as_ref().is_some_and(|insp| {
        matches!(
            insp.status_line.state,
            HookState::Installed(_) | HookState::InstalledDisabled(_)
        )
    });
    if is_owned && let Some(settings_path) = app.host_settings_path.clone() {
        match configure_status_line(
            &settings_path,
            StatusLinePatch {
                enabled: None,
                padding: Some(next),
                stack_with_default: None,
            },
        ) {
            Ok(_) => {
                let msg = format!("Updated statusLine padding={next}.");
                app.host_tab.last_outcome_msg = Some(msg.clone());
                app.host_tab.last_error = None;
                app.status_message = Some(msg);
                refresh_host_tab(app);
            }
            Err(err) => {
                app.host_tab.last_error = Some(err.to_string());
            }
        }
    }
}

fn toggle_status_line_stack(app: &mut WorkbenchApp) {
    let next = !app.host_tab.stack_with_default_draft;
    app.host_tab.stack_with_default_draft = next;

    let is_owned = app.host_tab.inspection.as_ref().is_some_and(|insp| {
        matches!(
            insp.status_line.state,
            HookState::Installed(_) | HookState::InstalledDisabled(_)
        )
    });
    if is_owned && let Some(settings_path) = app.host_settings_path.clone() {
        match configure_status_line(
            &settings_path,
            StatusLinePatch {
                enabled: None,
                padding: None,
                stack_with_default: Some(next),
            },
        ) {
            Ok(_) => {
                let msg = format!("Updated statusLine stack_with_default={next}.");
                app.host_tab.last_outcome_msg = Some(msg.clone());
                app.host_tab.last_error = None;
                app.status_message = Some(msg);
                refresh_host_tab(app);
            }
            Err(err) => {
                app.host_tab.last_error = Some(err.to_string());
            }
        }
    }
}

/// Moves focus to the next/previous interactive `[Host: agy]` row.
pub fn move_host_row(app: &mut WorkbenchApp, delta: isize) {
    let rows = build_host_tab_rows(app);
    if rows.is_empty() {
        app.host_tab.selected_row = 0;
        app.host_tab.scroll_offset = 0;
        return;
    }
    let len = rows.len();
    let start = app.host_tab.selected_row.min(len - 1);
    let mut next = if delta >= 0 {
        start.saturating_add(delta.unsigned_abs()).min(len - 1)
    } else {
        start.saturating_sub(delta.unsigned_abs())
    };

    if !rows[next].is_interactive() {
        let forward = delta >= 0;
        let mut candidate = next;
        let mut found = None;
        if forward {
            while candidate + 1 < len {
                candidate += 1;
                if rows[candidate].is_interactive() {
                    found = Some(candidate);
                    break;
                }
            }
        } else {
            while candidate > 0 {
                candidate -= 1;
                if rows[candidate].is_interactive() {
                    found = Some(candidate);
                    break;
                }
            }
        }
        next = found.unwrap_or_else(|| {
            if rows[start].is_interactive() {
                start
            } else {
                rows.iter()
                    .position(HostTabRow::is_interactive)
                    .unwrap_or(0)
            }
        });
    }

    app.host_tab.selected_row = next;
    ensure_host_visible(app, len);
}

fn ensure_host_visible(app: &mut WorkbenchApp, total_rows: usize) {
    let vis = app.host_tab.last_visible_rows.max(1);
    if total_rows == 0 {
        app.host_tab.selected_row = 0;
        app.host_tab.scroll_offset = 0;
        return;
    }
    if app.host_tab.selected_row >= total_rows {
        app.host_tab.selected_row = total_rows - 1;
    }
    if app.host_tab.selected_row < app.host_tab.scroll_offset {
        app.host_tab.scroll_offset = app.host_tab.selected_row;
    } else if app.host_tab.selected_row >= app.host_tab.scroll_offset + vis {
        app.host_tab.scroll_offset = app.host_tab.selected_row + 1 - vis;
    }
    let max_scroll = total_rows.saturating_sub(vis);
    if app.host_tab.scroll_offset > max_scroll {
        app.host_tab.scroll_offset = max_scroll;
    }
}

/// Applies keyboard/mouse activation (`delta == 0`) or stepping (`delta != 0`) on a Host row.
pub fn apply_host_row(app: &mut WorkbenchApp, row_idx: usize, delta: isize) {
    let rows = build_host_tab_rows(app);
    let Some(row) = rows.get(row_idx) else {
        return;
    };

    match row {
        HostTabRow::SectionHeader(_)
        | HostTabRow::StatusLineSummary
        | HostTabRow::TitleSummary
        | HostTabRow::DiagnosticItem(_) => {}
        HostTabRow::StatusLineInstall => {
            install_host_hook(app, HookKind::StatusLine, false);
        }
        HostTabRow::StatusLineToggleEnabled => {
            toggle_host_hook_enabled(app, HookKind::StatusLine);
        }
        HostTabRow::StatusLinePadding => {
            let step = if delta < 0 { -1 } else { 1 };
            adjust_status_line_padding(app, step);
        }
        HostTabRow::StatusLineStackWithDefault => {
            toggle_status_line_stack(app);
        }
        HostTabRow::StatusLineUninstall => {
            uninstall_host_hook(app, HookKind::StatusLine, false, false);
        }
        HostTabRow::StatusLineRestorePrevious => {
            uninstall_host_hook(app, HookKind::StatusLine, false, true);
        }
        HostTabRow::TitleInstall => {
            install_host_hook(app, HookKind::Title, false);
        }
        HostTabRow::TitleToggleEnabled => {
            toggle_host_hook_enabled(app, HookKind::Title);
        }
        HostTabRow::TitleUninstall => {
            uninstall_host_hook(app, HookKind::Title, false, false);
        }
        HostTabRow::TitleRestorePrevious => {
            uninstall_host_hook(app, HookKind::Title, false, true);
        }
        HostTabRow::RefreshDoctor => {
            refresh_host_tab(app);
        }
    }
}

/// Handles keyboard input when `[2] Main Pane` is focused on `WorkbenchTab::Host`.
pub fn handle_host_key(app: &mut WorkbenchApp, code: KeyCode) {
    let rows = build_host_tab_rows(app);
    match code {
        KeyCode::Up | KeyCode::Char('k') => move_host_row(app, -1),
        KeyCode::Down | KeyCode::Char('j') => move_host_row(app, 1),
        KeyCode::Home | KeyCode::Char('g') => {
            app.host_tab.selected_row = rows
                .iter()
                .position(HostTabRow::is_interactive)
                .unwrap_or(0);
            app.host_tab.scroll_offset = 0;
        }
        KeyCode::End | KeyCode::Char('G') => {
            app.host_tab.selected_row = rows
                .iter()
                .rposition(HostTabRow::is_interactive)
                .unwrap_or(rows.len().saturating_sub(1));
            ensure_host_visible(app, rows.len());
        }
        KeyCode::Left | KeyCode::Char('h') => {
            if matches!(
                rows.get(app.host_tab.selected_row),
                Some(HostTabRow::StatusLinePadding)
            ) {
                adjust_status_line_padding(app, -1);
            }
        }
        KeyCode::Right | KeyCode::Char('l') => {
            if matches!(
                rows.get(app.host_tab.selected_row),
                Some(HostTabRow::StatusLinePadding)
            ) {
                adjust_status_line_padding(app, 1);
            }
        }
        KeyCode::Enter | KeyCode::Char(' ') => apply_host_row(app, app.host_tab.selected_row, 0),
        KeyCode::Char('r') => refresh_host_tab(app),
        _ => {}
    }
}

/// Handles left mouse clicks inside the `[Host: agy]` main pane.
pub fn handle_host_click(app: &mut WorkbenchApp, col: u16, row: u16) -> bool {
    let Some((row_idx, rect)) = app
        .host_tab
        .row_rects
        .iter()
        .find(|(_, r)| rect_contains(*r, col, row))
        .copied()
    else {
        return false;
    };
    app.host_tab.selected_row = row_idx;
    let rows = build_host_tab_rows(app);
    let delta = if matches!(rows.get(row_idx), Some(HostTabRow::StatusLinePadding)) {
        let mid = rect.x + rect.width / 2;
        if col < mid { -1 } else { 1 }
    } else {
        0
    };
    apply_host_row(app, row_idx, delta);
    true
}

/// Renders the `[Host: agy]` hook lifecycle and doctor UI inside `[2] Main Pane`.
pub fn render_host_pane(frame: &mut Frame<'_>, app: &mut WorkbenchApp, area: Rect) {
    app.host_tab.row_rects.clear();
    if area.width < 8 || area.height < 3 {
        return;
    }

    if app.host_tab.inspection.is_none()
        && app.host_tab.report.is_none()
        && app.host_tab.last_error.is_none()
    {
        refresh_host_tab(app);
    }

    let mut next_y = area.y;
    let mut remaining_h = area.height;

    if let Some(ref err) = app.host_tab.last_error
        && remaining_h >= 2
    {
        frame.render_widget(
            Paragraph::new(Span::styled(
                format!("Error: {err}"),
                Style::default()
                    .fg(Color::LightRed)
                    .add_modifier(Modifier::BOLD),
            )),
            Rect {
                x: area.x,
                y: next_y,
                width: area.width,
                height: 1,
            },
        );
        next_y = next_y.saturating_add(1);
        remaining_h = remaining_h.saturating_sub(1);
    } else if let Some(ref msg) = app.host_tab.last_outcome_msg
        && remaining_h >= 2
    {
        frame.render_widget(
            Paragraph::new(Span::styled(msg.clone(), Style::default().fg(Color::Green))),
            Rect {
                x: area.x,
                y: next_y,
                width: area.width,
                height: 1,
            },
        );
        next_y = next_y.saturating_add(1);
        remaining_h = remaining_h.saturating_sub(1);
    }

    let rows = build_host_tab_rows(app);
    app.host_tab.last_row_count = rows.len();
    let vis = usize::from(remaining_h).max(1);
    app.host_tab.last_visible_rows = vis;
    ensure_host_visible(app, rows.len());

    let start = app.host_tab.scroll_offset;
    let end = (start + vis).min(rows.len());

    for (offset, row_idx) in (start..end).enumerate() {
        let row_y = next_y.saturating_add(u16::try_from(offset).unwrap_or(0));
        let row_rect = Rect {
            x: area.x,
            y: row_y,
            width: area.width,
            height: 1,
        };
        let row = &rows[row_idx];
        if row.is_interactive() {
            app.host_tab.row_rects.push((row_idx, row_rect));
        }

        let selected = row_idx == app.host_tab.selected_row;
        let line = format_host_row(row, app, area.width, selected);
        if selected {
            frame.render_widget(
                Paragraph::new(selected_row_line(line, row_rect.width, app.icons())),
                row_rect,
            );
        } else {
            frame.render_widget(Paragraph::new(line), row_rect);
        }
    }
}

fn format_host_row(
    row: &HostTabRow,
    app: &WorkbenchApp,
    row_width: u16,
    selected: bool,
) -> Line<'static> {
    let icons = app.icons();
    let prefix = icons.row_prefix(selected);
    let key_style = Style::default().fg(Color::Gray);
    let val_style = Style::default()
        .fg(Color::White)
        .add_modifier(Modifier::BOLD);

    let action_row = |label: &str, fg: Color, unselected_bold: bool, selected_bg: Color| {
        let mut spans = vec![Span::raw(prefix)];
        spans.extend(action_button_slot_spans(
            label,
            selected,
            fg,
            unselected_bold,
            Color::Black,
            selected_bg,
            Some(Color::DarkGray),
            false,
            icons,
        ));
        Line::from(spans)
    };

    match row {
        HostTabRow::SectionHeader(title) => section_divider_line(title, usize::from(row_width)),
        HostTabRow::StatusLineSummary => {
            let summary =
                hook_summary_text(app.host_tab.inspection.as_ref().map(|i| &i.status_line));
            split_form_row_line(
                "  ",
                "statusLine",
                key_style,
                vec![Span::styled(summary, key_style)],
                row_width,
                false,
                icons,
            )
            .0
        }
        HostTabRow::TitleSummary => {
            let summary = hook_summary_text(app.host_tab.inspection.as_ref().map(|i| &i.title));
            split_form_row_line(
                "  ",
                "title",
                key_style,
                vec![Span::styled(summary, key_style)],
                row_width,
                false,
                icons,
            )
            .0
        }
        HostTabRow::StatusLineInstall => {
            let (label, color) = if hook_is_stale(app, HookKind::StatusLine) {
                ("Point statusLine Hook to Current Binary", Color::Yellow)
            } else {
                ("\u{2713} Install / Update statusLine Hook", Color::Green)
            };
            action_row(label, color, true, color)
        }
        HostTabRow::StatusLineToggleEnabled => action_row(
            "Toggle statusLine Enabled/Disabled",
            Color::White,
            true,
            Color::Cyan,
        ),
        HostTabRow::StatusLinePadding => {
            split_form_row_line(
                prefix,
                "statusLine padding",
                key_style,
                vec![Span::styled(
                    stepper_text(&app.host_tab.padding_draft.to_string()),
                    val_style,
                )],
                row_width,
                selected,
                icons,
            )
            .0
        }
        HostTabRow::StatusLineStackWithDefault => {
            split_form_row_line(
                prefix,
                "stack_with_default",
                key_style,
                semantic_switch_spans(app.host_tab.stack_with_default_draft, "On", "Off", icons),
                row_width,
                selected,
                icons,
            )
            .0
        }
        HostTabRow::StatusLineUninstall => action_row(
            "\u{00d7} Uninstall statusLine Hook",
            Color::LightRed,
            false,
            Color::LightRed,
        ),
        HostTabRow::StatusLineRestorePrevious => {
            let has_snap = app
                .host_tab
                .inspection
                .as_ref()
                .is_some_and(|i| i.status_line.has_displaced_snapshot);
            let (label, color, selected_bg) = if has_snap {
                (
                    "\u{21ba} Uninstall & Restore Previous statusLine",
                    Color::Cyan,
                    Color::Cyan,
                )
            } else {
                (
                    "Uninstall & Restore Previous statusLine (no snapshot)",
                    Color::DarkGray,
                    Color::Gray,
                )
            };
            action_row(label, color, has_snap, selected_bg)
        }
        HostTabRow::TitleInstall => {
            let (label, color) = if hook_is_stale(app, HookKind::Title) {
                ("Point title Hook to Current Binary", Color::Yellow)
            } else {
                ("\u{2713} Install / Update title Hook", Color::Green)
            };
            action_row(label, color, true, color)
        }
        HostTabRow::TitleToggleEnabled => action_row(
            "Toggle title Enabled/Disabled",
            Color::White,
            true,
            Color::Cyan,
        ),
        HostTabRow::TitleUninstall => action_row(
            "\u{00d7} Uninstall title Hook",
            Color::LightRed,
            false,
            Color::LightRed,
        ),
        HostTabRow::TitleRestorePrevious => {
            let has_snap = app
                .host_tab
                .inspection
                .as_ref()
                .is_some_and(|i| i.title.has_displaced_snapshot);
            let (label, color, selected_bg) = if has_snap {
                (
                    "\u{21ba} Uninstall & Restore Previous title",
                    Color::Cyan,
                    Color::Cyan,
                )
            } else {
                (
                    "Uninstall & Restore Previous title (no snapshot)",
                    Color::DarkGray,
                    Color::Gray,
                )
            };
            action_row(label, color, has_snap, selected_bg)
        }
        HostTabRow::RefreshDoctor => {
            action_row("Refresh / Run Doctor (r)", Color::Cyan, true, Color::Cyan)
        }
        HostTabRow::DiagnosticItem(idx) => {
            if let Some(diag) = app
                .host_tab
                .report
                .as_ref()
                .and_then(|r| r.diagnostics.get(*idx))
            {
                let (tag, color) = match diag.severity {
                    DiagnosticSeverity::Ok => (icons.status_ok, Color::Green),
                    DiagnosticSeverity::Warn => (icons.status_warn, Color::Yellow),
                    DiagnosticSeverity::Error => (icons.status_error, Color::LightRed),
                };
                let rem = diag
                    .remediation
                    .as_ref()
                    .map_or_else(String::new, |r| format!(" \u{00b7} Fix: {r}"));
                Line::from(vec![
                    Span::styled(
                        format!("  {tag} "),
                        Style::default().fg(color).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(format!("{}: {}{rem}", diag.code, diag.message), key_style),
                ])
            } else {
                Line::from("")
            }
        }
    }
}

fn hook_summary_text(insp: Option<&crate::host::HookInspection>) -> String {
    let Some(insp) = insp else {
        return "Unavailable".to_owned();
    };
    let snap = if insp.has_displaced_snapshot {
        " \u{00b7} backup in sidecar"
    } else {
        ""
    };
    match &insp.state {
        HookState::NotInstalled => format!("Not installed{snap}"),
        HookState::Installed(h) => format!("Installed (enabled) -> {}{snap}", h.command),
        HookState::InstalledDisabled(h) => format!("Installed (disabled) -> {}{snap}", h.command),
        HookState::ExternalCommand {
            command, enabled, ..
        } => {
            let state = if *enabled { "enabled" } else { "disabled" };
            format!("External ({state}) -> {command}{snap}")
        }
        HookState::InvalidShape { reason, .. } => format!("Invalid shape ({reason}){snap}"),
    }
}

/// Renders host paths, command previews, and full doctor remediation in the `[3]` side pane.
pub fn render_host_details(frame: &mut Frame<'_>, app: &WorkbenchApp, area: Rect) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let icons = app.icons();
    let width = usize::from(area.width);
    let mut lines = Vec::new();
    lines.push(section_divider_line("Antigravity CLI Host Bridge", width));
    let host_p = app
        .host_settings_path
        .as_ref()
        .map_or_else(|| "<unresolved>".to_owned(), |p| p.display().to_string());
    let sidecar_p = app
        .sidecar_path
        .as_ref()
        .map_or_else(|| "<unresolved>".to_owned(), |p| p.display().to_string());
    lines.push(Line::from(format!("settings.json: {host_p}")));
    lines.push(Line::from(format!("sidecar: {sidecar_p}")));

    if let Ok(sl_cmd) = format_host_tab_hook_command(app, HookKind::StatusLine) {
        lines.push(Line::from(format!("statusLine cmd: {sl_cmd}")));
    }
    if let Ok(title_cmd) = format_host_tab_hook_command(app, HookKind::Title) {
        lines.push(Line::from(format!("title cmd: {title_cmd}")));
    }

    if let Some(ref report) = app.host_tab.report {
        lines.push(Line::from(String::new()));
        lines.push(section_divider_line(
            &format!("Doctor ({})", report.overall_severity()),
            width,
        ));
        for diag in &report.diagnostics {
            let (tag, color) = match diag.severity {
                DiagnosticSeverity::Ok => (icons.status_ok, Color::Green),
                DiagnosticSeverity::Warn => (icons.status_warn, Color::Yellow),
                DiagnosticSeverity::Error => (icons.status_error, Color::LightRed),
            };
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{tag} "),
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{}: {}", diag.code, diag.message),
                    Style::default().fg(color),
                ),
            ]));
            if let Some(ref rem) = diag.remediation {
                lines.push(Line::from(Span::styled(
                    format!("  Remediation: {rem}"),
                    Style::default().fg(Color::Gray),
                )));
            }
        }
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use serde_json::{Value, json};

    use super::*;
    use crate::config::{Config, ConfigStatus};
    use crate::host::{CommandEnv, displaced_hooks_sidecar_path};
    use crate::render::RenderOptions;
    use crate::tui::app::WorkbenchPrefs;

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let id = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy-statusline-host-tab-{label}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn host_test_app(dir: &std::path::Path) -> (WorkbenchApp, PathBuf, PathBuf) {
        let host_settings = dir.join("agy").join("settings.json");
        let cfg_dir = dir.join("cfg");
        fs::create_dir_all(host_settings.parent().unwrap()).expect("create host dir");
        fs::create_dir_all(&cfg_dir).expect("create cfg dir");
        let sidecar = displaced_hooks_sidecar_path(&cfg_dir);

        let mut cfg = Config::default();
        WorkbenchPrefs {
            welcome_dismissed: true,
            ..WorkbenchPrefs::default()
        }
        .write_to_config(&mut cfg);

        let app = WorkbenchApp::new(
            cfg,
            Some(cfg_dir.join("settings.json")),
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        )
        .with_host_paths(
            Some(host_settings.clone()),
            Some(sidecar.clone()),
            None,
            CommandEnv {
                path_env: None,
                current_exe: Some(PathBuf::from("/usr/local/bin/agy-statusline")),
                is_windows: false,
            },
            None,
        );
        (app, host_settings, sidecar)
    }

    #[test]
    fn install_configure_and_uninstall_hooks_update_settings_and_diagnostics() {
        let dir = temp_dir("lifecycle");
        let (mut app, host_settings, _sidecar) = host_test_app(&dir);
        refresh_host_tab(&mut app);

        assert!(install_host_hook(&mut app, HookKind::StatusLine, false));
        assert!(install_host_hook(&mut app, HookKind::Title, false));
        adjust_status_line_padding(&mut app, 2);
        toggle_status_line_stack(&mut app);

        let raw: Value =
            serde_json::from_str(&fs::read_to_string(&host_settings).unwrap()).unwrap();
        assert_eq!(raw["statusLine"]["padding"], json!(2));
        assert_eq!(raw["statusLine"]["stack_with_default"], json!(true));
        assert!(
            raw["title"]["command"]
                .as_str()
                .unwrap()
                .contains("--title")
        );

        assert!(uninstall_host_hook(
            &mut app,
            HookKind::StatusLine,
            false,
            false
        ));
        assert!(uninstall_host_hook(&mut app, HookKind::Title, false, false));
        let raw_after: Value =
            serde_json::from_str(&fs::read_to_string(&host_settings).unwrap()).unwrap();
        assert!(raw_after.get("statusLine").is_none());
        assert!(raw_after.get("title").is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn external_hook_conflict_requires_force_confirmation_and_supports_restore_previous() {
        let dir = temp_dir("conflict-restore");
        let (mut app, host_settings, _sidecar) = host_test_app(&dir);
        let original_block = json!({
            "type": "command",
            "command": "third-party-status --json"
        });
        fs::write(
            &host_settings,
            serde_json::to_string_pretty(&json!({ "statusLine": original_block })).unwrap(),
        )
        .unwrap();

        refresh_host_tab(&mut app);
        // Without force -> opens HostForceOverwrite confirmation without mutating disk.
        assert!(!install_host_hook(&mut app, HookKind::StatusLine, false));
        assert!(matches!(
            app.dialogs.active,
            ActiveDialog::HostForceOverwrite(HostForceOverwriteDialog {
                hook: HookKind::StatusLine,
                action: HostConflictAction::Install,
                ..
            })
        ));
        let unchanged: Value =
            serde_json::from_str(&fs::read_to_string(&host_settings).unwrap()).unwrap();
        assert_eq!(unchanged["statusLine"], original_block);

        // Confirm with force=true -> snapshots displaced hook and installs ours.
        app.dialogs.close();
        assert!(install_host_hook(&mut app, HookKind::StatusLine, true));
        assert!(
            app.host_tab
                .inspection
                .as_ref()
                .unwrap()
                .status_line
                .has_displaced_snapshot
        );

        // Uninstall & Restore Previous -> restores exact third-party block.
        assert!(uninstall_host_hook(
            &mut app,
            HookKind::StatusLine,
            false,
            true
        ));
        let restored: Value =
            serde_json::from_str(&fs::read_to_string(&host_settings).unwrap()).unwrap();
        assert_eq!(restored["statusLine"], original_block);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_hook_shows_repoint_row_and_rewrites_to_current_exe_absolute_path() {
        let dir = temp_dir("stale-repoint");
        let old_dir = dir.join("old_bin");
        let new_dir = dir.join("new_bin");
        fs::create_dir_all(&old_dir).unwrap();
        fs::create_dir_all(&new_dir).unwrap();
        let binary_name = if cfg!(windows) {
            "agy-statusline.exe"
        } else {
            "agy-statusline"
        };
        let old_bin = old_dir.join(binary_name);
        let new_bin = new_dir.join(binary_name);
        fs::write(&old_bin, b"#!/bin/sh\n").unwrap();
        fs::write(&new_bin, b"#!/bin/sh\n# newer build\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&old_bin, fs::Permissions::from_mode(0o755)).unwrap();
            fs::set_permissions(&new_bin, fs::Permissions::from_mode(0o755)).unwrap();
        }

        let (mut app, host_settings, _sidecar) = host_test_app(&dir);
        app.command_env = CommandEnv {
            path_env: Some(std::env::join_paths([&old_dir]).unwrap()),
            current_exe: Some(new_bin.clone()),
            is_windows: cfg!(windows),
        };

        fs::write(
            &host_settings,
            serde_json::to_string_pretty(&json!({
                "statusLine": {
                    "type": "command",
                    "command": "agy-statusline",
                    "enabled": true
                }
            }))
            .unwrap(),
        )
        .unwrap();

        refresh_host_tab(&mut app);
        assert!(hook_is_stale(&app, HookKind::StatusLine));
        assert!(!hook_is_stale(&app, HookKind::Title));

        let stale_row = format_host_row(&HostTabRow::StatusLineInstall, &app, 60, false);
        let stale_text: String = stale_row.spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(stale_text, "  ( Point statusLine Hook to Current Binary )");
        assert_eq!(stale_row.spans[1].style.fg, Some(Color::Yellow));

        let preview_cmd = format_host_tab_hook_command(&app, HookKind::StatusLine).unwrap();
        assert!(preview_cmd.contains(&new_bin.display().to_string()));

        // Activating StatusLineInstall rewrites hook to `current_exe` absolute path and clears stale warning.
        assert!(install_host_hook(&mut app, HookKind::StatusLine, false));
        assert!(!hook_is_stale(&app, HookKind::StatusLine));
        let disk: Value =
            serde_json::from_str(&fs::read_to_string(&host_settings).unwrap()).unwrap();
        assert!(
            disk["statusLine"]["command"]
                .as_str()
                .unwrap()
                .contains(&new_bin.display().to_string())
        );

        let healthy_row = format_host_row(&HostTabRow::StatusLineInstall, &app, 60, false);
        let healthy_text: String = healthy_row
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert_eq!(
            healthy_text,
            "  ( \u{2713} Install / Update statusLine Hook )"
        );
        assert_eq!(healthy_row.spans[1].style.fg, Some(Color::Green));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn host_rows_and_details_use_rounded_dividers_switches_steppers_and_unbracketed_badges() {
        let dir = temp_dir("rounded-host");
        let (mut app, _host_settings, _sidecar) = host_test_app(&dir);
        app.config.globals.nerd_font = crate::config::NerdFontMode::Off;
        refresh_host_tab(&mut app);

        let line_text =
            |line: &Line<'_>| -> String { line.spans.iter().map(|s| s.content.as_ref()).collect() };

        let header = format_host_row(
            &HostTabRow::SectionHeader("statusLine Hook"),
            &app,
            32,
            false,
        );
        assert_eq!(line_text(&header), "── statusLine Hook ─────────────");

        let padding = format_host_row(&HostTabRow::StatusLinePadding, &app, 40, false);
        let padding_text = line_text(&padding);
        assert!(
            padding_text.starts_with("  statusLine padding ") && padding_text.ends_with("‹ 0 ›")
        );
        assert!(padding_text.contains('·'));

        let stack_off = format_host_row(&HostTabRow::StatusLineStackWithDefault, &app, 40, false);
        let stack_off_text = line_text(&stack_off);
        assert!(
            stack_off_text.starts_with("  stack_with_default ")
                && stack_off_text.ends_with("(○─) Off")
        );
        assert!(stack_off_text.contains('·'));

        app.host_tab.stack_with_default_draft = true;
        let stack_on = format_host_row(&HostTabRow::StatusLineStackWithDefault, &app, 40, true);
        let stack_on_text = line_text(&stack_on);
        assert!(
            stack_on_text.starts_with("▸ stack_with_default ")
                && stack_on_text.ends_with("(─●) On")
        );
        assert!(!stack_on_text.contains('·'));

        let refresh = format_host_row(&HostTabRow::RefreshDoctor, &app, 40, false);
        assert_eq!(line_text(&refresh), "  ( Refresh / Run Doctor (r) )");

        let diag_count = app
            .host_tab
            .report
            .as_ref()
            .map_or(0, |r| r.diagnostics.len());
        assert!(diag_count > 0);
        for idx in 0..diag_count {
            let text = line_text(&format_host_row(
                &HostTabRow::DiagnosticItem(idx),
                &app,
                80,
                false,
            ));
            assert!(
                !text.contains("[● OK]") && !text.contains("[▲ WARN]") && !text.contains("[× ERR]")
            );
            assert!(
                text.contains("● OK") || text.contains("▲ WARN") || text.contains("× ERR"),
                "unexpected diagnostic badge: {text}"
            );
        }

        // Verify Nerd Font mode badges, right-capped selected rows, and tight rounded-capped action buttons.
        app.config.globals.nerd_font = crate::config::NerdFontMode::On;
        let nf_stack = format_host_row(&HostTabRow::StatusLineStackWithDefault, &app, 40, false);
        let nf_stack_text = line_text(&nf_stack);
        assert!(
            nf_stack_text.starts_with("  stack_with_default ")
                && nf_stack_text.ends_with("\u{f205} On")
        );
        let nf_refresh_sel = format_host_row(&HostTabRow::RefreshDoctor, &app, 40, true);
        assert_eq!(
            line_text(&nf_refresh_sel),
            "\u{f0da} \u{e0b6}Refresh / Run Doctor (r)\u{e0b4}"
        );
        let nf_diag = line_text(&format_host_row(
            &HostTabRow::DiagnosticItem(0),
            &app,
            80,
            false,
        ));
        assert!(
            !nf_diag.contains("[\u{f00c}]")
                && !nf_diag.contains("[\u{f071}]")
                && !nf_diag.contains("[\u{f00d}]")
        );

        // Verify render_host_pane renders right-capped selected row under NF ON.
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let pane_area = Rect::new(0, 0, 64, 24);
        let mut pane_term =
            Terminal::new(TestBackend::new(pane_area.width, pane_area.height)).expect("terminal");
        app.host_tab.selected_row = 2; // StatusLineInstall
        pane_term
            .draw(|frame| render_host_pane(frame, &mut app, pane_area))
            .expect("draw host pane");
        let pane_buf = pane_term.backend().buffer();
        let sel_rect = app
            .host_tab
            .row_rects
            .iter()
            .find(|(idx, _)| *idx == 2)
            .expect("selected host rect")
            .1;
        assert_eq!(
            pane_buf[(sel_rect.right() - 1, sel_rect.y)].symbol(),
            "\u{e0b4}"
        );
        assert_eq!(
            pane_buf[(sel_rect.right() - 1, sel_rect.y)].fg,
            Color::DarkGray
        );
        assert_eq!(
            pane_buf[(sel_rect.right() - 1, sel_rect.y)].bg,
            Color::Reset
        );

        // Verify render_host_details uses section dividers and unbracketed status badges.
        app.config.globals.nerd_font = crate::config::NerdFontMode::Off;
        let det_area = Rect::new(0, 0, 64, 24);
        let mut det_term =
            Terminal::new(TestBackend::new(det_area.width, det_area.height)).expect("terminal");
        det_term
            .draw(|frame| {
                render_host_details(frame, &app, det_area);
            })
            .expect("draw host details");
        let det_buf = det_term.backend().buffer();
        let det_text: String = (0..det_area.height)
            .map(|y| {
                (0..det_area.width)
                    .map(|x| det_buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(det_text.contains("── Antigravity CLI Host Bridge ──"));
        assert!(det_text.contains("── Doctor ("));
        assert!(
            det_text.contains("● OK") || det_text.contains("▲ WARN") || det_text.contains("× ERR")
        );
        assert!(
            !det_text.contains("[OK]")
                && !det_text.contains("[WARN]")
                && !det_text.contains("[ERR]")
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
