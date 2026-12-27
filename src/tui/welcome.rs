//! First-run Welcome startup window backed by `_local.workbench.welcome_dismissed`.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

use crate::config::{
    ConfigStatus, LOCAL_METADATA_KEY, NerdFontMode, Preset, PresetApplyOptions, PresetApplyScope,
    SaveOptions, ThemeKind, apply_preset, builtin_color_presets, builtin_presets, save_config,
    widget_ids,
};
use crate::host::{
    CommandEnv, CommandFormatError, CommandFormatOptions, CommandStrategy, HookError, HookKind,
    HookState, InstallHookRequest, UninstallHookRequest, format_hook_command, inspect_hooks,
    install_hook, toggle_hook, uninstall_hook,
};
use crate::render::display_width_plain;
use crate::tui::app::{
    ActiveDialog, HostConflictAction, HostForceOverwriteDialog, WorkbenchApp, WorkbenchPrefs,
};
use crate::tui::icons::TuiIcons;
use crate::tui::interaction::rect_contains;
use crate::tui::render_bridge::color_spec_to_ratatui;
use crate::tui::style::{
    action_button_slot_spans, action_pill_span, rounded_block, selected_row_line,
    semantic_switch_spans, soft_pill_spans_on_bg, split_form_row_line, stepper_text,
};

const NERD_FONT_MODES: &[NerdFontMode] = &[NerdFontMode::Auto, NerdFontMode::On, NerdFontMode::Off];

/// Single row inside the Welcome startup modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WelcomeRow {
    /// Non-interactive welcome heading.
    IntroHeader(&'static str),
    /// Non-interactive explanatory copy.
    IntroNote(&'static str),
    /// Starter layout preset quick-pick (`Keep Current` + built-in `Layout` presets).
    StarterPreset,
    /// Starter color palette quick-pick (`Keep Current` + built-in `Color` presets).
    StarterColor,
    /// `config.globals.nerd_font` quick selector (`Auto | On | Off`).
    NerdFont,
    /// Opt-in experimental mouse drag-and-drop checkbox.
    DragAndDrop,
    /// Explicit terminal/tmux/SSH flakiness caveat for drag-and-drop.
    DragCaveat(&'static str),
    /// Optional `agy` `statusLine` hook setup toggle.
    HookStatusLine,
    /// Optional `agy` `title` hook setup toggle.
    HookTitle,
    /// `"Don't show again"` checkbox (unchecked by default).
    DontShowAgain,
    /// `( ✓ Start Editing )` confirmation button.
    StartEditing,
}

impl WelcomeRow {
    /// Returns `true` when this row accepts focus or activation.
    #[must_use]
    pub const fn is_interactive(&self) -> bool {
        !matches!(
            self,
            Self::IntroHeader(_) | Self::IntroNote(_) | Self::DragCaveat(_)
        )
    }
}

/// Ordered list of rows rendered inside the Welcome startup modal.
#[must_use]
pub fn build_welcome_rows() -> Vec<WelcomeRow> {
    vec![
        WelcomeRow::IntroHeader("Welcome to agy-statusline Live Workbench"),
        WelcomeRow::IntroNote(
            "Build your status line and window title live. Previews update behind this window.",
        ),
        WelcomeRow::StarterPreset,
        WelcomeRow::StarterColor,
        WelcomeRow::NerdFont,
        WelcomeRow::DragAndDrop,
        WelcomeRow::DragCaveat("Note: May be flaky in some terminals, tmux, or SSH."),
        WelcomeRow::HookStatusLine,
        WelcomeRow::HookTitle,
        WelcomeRow::DontShowAgain,
        WelcomeRow::StartEditing,
    ]
}

/// Moves focus to the next/previous interactive Welcome row.
pub fn move_welcome_row(app: &mut WorkbenchApp, delta: isize) {
    let rows = build_welcome_rows();
    if rows.is_empty() {
        return;
    }
    let len = rows.len();
    let start = app.welcome.selected_row.min(len - 1);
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
                    .position(WelcomeRow::is_interactive)
                    .unwrap_or(0)
            }
        });
    }

    app.welcome.selected_row = next;
    ensure_welcome_visible(app, len);
}

fn ensure_welcome_visible(app: &mut WorkbenchApp, total_rows: usize) {
    let vis = app.welcome.last_visible_rows.max(1);
    if total_rows == 0 {
        app.welcome.selected_row = 0;
        app.welcome.scroll_offset = 0;
        return;
    }
    if app.welcome.selected_row >= total_rows {
        app.welcome.selected_row = total_rows - 1;
    }
    if app.welcome.selected_row < app.welcome.scroll_offset {
        app.welcome.scroll_offset = app.welcome.selected_row;
    } else if app.welcome.selected_row >= app.welcome.scroll_offset + vis {
        app.welcome.scroll_offset = app.welcome.selected_row + 1 - vis;
    }
    let max_scroll = total_rows.saturating_sub(vis);
    if app.welcome.scroll_offset > max_scroll {
        app.welcome.scroll_offset = max_scroll;
    }
}

/// Applies keyboard/mouse activation (`delta == 0`) or stepping (`delta != 0`) on a Welcome row.
pub fn apply_welcome_row(app: &mut WorkbenchApp, row_idx: usize, delta: isize) {
    let rows = build_welcome_rows();
    let Some(row) = rows.get(row_idx) else {
        return;
    };

    match row {
        WelcomeRow::IntroHeader(_) | WelcomeRow::IntroNote(_) | WelcomeRow::DragCaveat(_) => {}
        WelcomeRow::StarterPreset => {
            let step = if delta < 0 { -1isize } else { 1isize };
            cycle_starter_preset(app, step);
        }
        WelcomeRow::StarterColor => {
            let step = if delta < 0 { -1isize } else { 1isize };
            cycle_starter_color(app, step);
        }
        WelcomeRow::NerdFont => {
            let step = if delta < 0 { -1isize } else { 1isize };
            cycle_welcome_nerd_font(app, step);
        }
        WelcomeRow::DragAndDrop => {
            app.welcome.drag_and_drop = !app.welcome.drag_and_drop;
        }
        WelcomeRow::HookStatusLine => {
            toggle_welcome_hook(app, HookKind::StatusLine);
        }
        WelcomeRow::HookTitle => {
            toggle_welcome_hook(app, HookKind::Title);
        }
        WelcomeRow::DontShowAgain => {
            app.welcome.dont_show_again = !app.welcome.dont_show_again;
        }
        WelcomeRow::StartEditing => {
            dismiss_welcome(app);
        }
    }
}

fn welcome_layout_presets() -> Vec<Preset> {
    builtin_presets()
        .into_iter()
        .filter(|preset| preset.kind == ThemeKind::Layout)
        .collect()
}

fn compose_welcome_config(
    base: &crate::config::Config,
    layout: Option<&Preset>,
    color: Option<&Preset>,
) -> Option<(String, crate::config::Config)> {
    if layout.is_none() && color.is_none() {
        return None;
    }
    let mut working = base.clone();
    if let Some(layout_preset) = layout {
        working = apply_preset(
            &working,
            layout_preset,
            PresetApplyOptions {
                scope: PresetApplyScope::LayoutAndVisual,
                include_title: true,
            },
        )
        .config;
    }
    if let Some(color_preset) = color {
        working = apply_preset(
            &working,
            color_preset,
            PresetApplyOptions {
                scope: PresetApplyScope::LayoutAndVisual,
                include_title: false,
            },
        )
        .config;
    }
    if let Some(local) = base.extra.get(LOCAL_METADATA_KEY) {
        working
            .extra
            .insert(LOCAL_METADATA_KEY.to_owned(), local.clone());
    }
    let name = match (layout, color) {
        (Some(l), Some(c)) => format!("{} + {}", l.name, c.name),
        (Some(l), None) => l.name.clone(),
        (None, Some(c)) => c.name.clone(),
        (None, None) => unreachable!(),
    };
    Some((name, working))
}

/// Composes the selected Welcome starter layout and starter color onto a staged live preview
/// without mutating `app.config`.
pub fn stage_welcome_preview(app: &mut WorkbenchApp) {
    let layouts = welcome_layout_presets();
    let colors = builtin_color_presets();
    let chosen_layout = app
        .welcome
        .selected_preset_idx
        .checked_sub(1)
        .and_then(|idx| layouts.get(idx));
    let chosen_color = app
        .welcome
        .selected_color_idx
        .checked_sub(1)
        .and_then(|idx| colors.get(idx));
    app.welcome.staged_preview = compose_welcome_config(&app.config, chosen_layout, chosen_color);
}

fn cycle_starter_preset(app: &mut WorkbenchApp, delta: isize) {
    let layouts = welcome_layout_presets();
    let total_choices = layouts.len() + 1; // 0 = Keep Current
    let cur = app.welcome.selected_preset_idx.min(layouts.len()) as isize;
    let next = (cur + delta).rem_euclid(total_choices as isize) as usize;
    app.welcome.selected_preset_idx = next;
    stage_welcome_preview(app);
}

fn cycle_starter_color(app: &mut WorkbenchApp, delta: isize) {
    let colors = builtin_color_presets();
    let total_choices = colors.len() + 1; // 0 = Keep Current
    let cur = app.welcome.selected_color_idx.min(colors.len()) as isize;
    let next = (cur + delta).rem_euclid(total_choices as isize) as usize;
    app.welcome.selected_color_idx = next;
    stage_welcome_preview(app);
}

fn cycle_welcome_nerd_font(app: &mut WorkbenchApp, delta: isize) {
    let current = app.effective_preview_config().globals.nerd_font;
    let pos = NERD_FONT_MODES
        .iter()
        .position(|&m| m == current)
        .unwrap_or(0);
    let next_mode =
        NERD_FONT_MODES[(pos as isize + delta).rem_euclid(NERD_FONT_MODES.len() as isize) as usize];
    app.mutate_config(|cfg| cfg.globals.nerd_font = next_mode);
    stage_welcome_preview(app);
}

fn toggle_welcome_hook(app: &mut WorkbenchApp, hook: HookKind) {
    let (Some(host_path), Some(sidecar_path)) =
        (app.host_settings_path.clone(), app.sidecar_path.clone())
    else {
        app.welcome.hook_feedback =
            Some("Host settings path unavailable; configure hooks in [Host: agy] (F7).".to_owned());
        return;
    };

    let inspection = match inspect_hooks(&host_path, &sidecar_path) {
        Ok(insp) => insp,
        Err(err) => {
            app.welcome.hook_feedback = Some(format!("Failed to inspect host hooks: {err}"));
            return;
        }
    };

    let slot_state = match hook {
        HookKind::StatusLine => &inspection.status_line.state,
        HookKind::Title => &inspection.title.state,
    };

    match slot_state {
        HookState::Installed(_) => {
            match uninstall_hook(&host_path, &sidecar_path, UninstallHookRequest::new(hook)) {
                Ok(_) => {
                    app.welcome.hook_feedback =
                        Some(format!("Uninstalled agy {} hook.", hook.settings_key()));
                }
                Err(err) => {
                    app.welcome.hook_feedback = Some(format!("Uninstall failed: {err}"));
                }
            }
        }
        HookState::InstalledDisabled(_) => match toggle_hook(&host_path, hook, true) {
            Ok(_) => {
                app.welcome.hook_feedback =
                    Some(format!("Enabled agy {} hook.", hook.settings_key()));
            }
            Err(err) => {
                app.welcome.hook_feedback = Some(format!("Enable failed: {err}"));
            }
        },
        _ => {
            let command = match format_hook_command_with_fallback(
                hook,
                app.cli_config_override.as_deref(),
                &app.command_env,
            ) {
                Ok(cmd) => cmd,
                Err(err) => {
                    app.welcome.hook_feedback = Some(format!("Command format error: {err}"));
                    return;
                }
            };
            let request = match hook {
                HookKind::StatusLine => InstallHookRequest::status_line(command, None, false),
                HookKind::Title => InstallHookRequest::title(command, None, false),
            };
            match install_hook(&host_path, &sidecar_path, request) {
                Ok(_) => {
                    app.welcome.hook_feedback =
                        Some(format!("Installed agy {} hook.", hook.settings_key()));
                }
                Err(HookError::ExternalCommandConflict { hook, reason }) => {
                    app.welcome.hook_feedback = Some(format!(
                        "Conflict on {}: {reason}. Confirm overwrite or cancel.",
                        hook.settings_key()
                    ));
                    app.dialogs.active =
                        ActiveDialog::HostForceOverwrite(HostForceOverwriteDialog {
                            hook,
                            conflict_summary: reason,
                            action: HostConflictAction::Install,
                            selected_action: 1,
                            error: None,
                            window_rect: Rect::default(),
                            close_button_rect: Rect::default(),
                            action_rects: [Rect::default(); 2],
                        });
                }
                Err(err) => {
                    app.welcome.hook_feedback = Some(format!("Install failed: {err}"));
                }
            }
        }
    }

    app.refresh_welcome_hook_status();
}

pub(crate) fn format_hook_command_with_fallback(
    hook: HookKind,
    cli_config: Option<&std::path::Path>,
    env: &CommandEnv,
) -> Result<String, CommandFormatError> {
    let auto_opts = CommandFormatOptions {
        strategy: CommandStrategy::Auto,
        config_path: cli_config.map(std::path::Path::to_path_buf),
    };
    match format_hook_command(hook, &auto_opts, env) {
        Err(CommandFormatError::MissingCurrentExecutable) => {
            let bare_opts = CommandFormatOptions {
                strategy: CommandStrategy::BareName,
                config_path: cli_config.map(std::path::Path::to_path_buf),
            };
            format_hook_command(hook, &bare_opts, env)
        }
        other => other,
    }
}

/// Dismisses the Welcome modal, committing any chosen starter layout/color and `_local.workbench` prefs.
pub fn dismiss_welcome(app: &mut WorkbenchApp) {
    let layouts = welcome_layout_presets();
    let colors = builtin_color_presets();
    let chosen_layout = app
        .welcome
        .selected_preset_idx
        .checked_sub(1)
        .and_then(|idx| layouts.get(idx))
        .cloned();
    let chosen_color = app
        .welcome
        .selected_color_idx
        .checked_sub(1)
        .and_then(|idx| colors.get(idx))
        .cloned();

    let prev_prefs = app.prefs();
    let new_prefs = WorkbenchPrefs {
        welcome_dismissed: app.welcome.dont_show_again,
        drag_and_drop: app.welcome.drag_and_drop,
        hover_feedback: prev_prefs.hover_feedback,
    };

    if let Some((label, composed)) =
        compose_welcome_config(&app.config, chosen_layout.as_ref(), chosen_color.as_ref())
    {
        // Apply `_local.workbench` preferences first so `Ctrl+Z` undoes the starter choices
        // back to the prior layout/colors while preserving `_local.workbench`.
        if new_prefs != prev_prefs {
            new_prefs.write_to_config(&mut app.config);
        }
        let mut final_cfg = composed;
        if new_prefs != prev_prefs {
            new_prefs.write_to_config(&mut final_cfg);
        }
        app.mutate_config(|cfg| *cfg = final_cfg);
        app.status_message = Some(format!("Starter preset '{label}' applied."));
    } else if new_prefs != prev_prefs {
        app.mutate_config(|cfg| new_prefs.write_to_config(cfg));
    }

    if app.welcome.dont_show_again
        && !app.config_status.is_degraded()
        && let Some(path) = app.config_path.clone()
    {
        let mut saved_with_prefs = app.saved_config.clone();
        let mut saved_prefs = WorkbenchPrefs::from_config(&saved_with_prefs);
        saved_prefs.welcome_dismissed = true;
        if chosen_layout.is_none() && chosen_color.is_none() {
            saved_prefs.drag_and_drop = app.welcome.drag_and_drop;
        }
        saved_prefs.write_to_config(&mut saved_with_prefs);

        if app.config == saved_with_prefs {
            if save_config(&path, &app.config, SaveOptions::default()).is_ok() {
                app.mark_saved();
                app.config_status = ConfigStatus::Healthy;
            }
        } else if save_config(&path, &saved_with_prefs, SaveOptions::default()).is_ok() {
            app.saved_config = saved_with_prefs;
            app.config_status = ConfigStatus::Healthy;
        }
    }

    app.welcome.open = false;
    app.welcome.staged_preview = None;
}

/// Handles a left mouse click inside the open Welcome modal.
pub fn handle_welcome_click(app: &mut WorkbenchApp, col: u16, row: u16) -> bool {
    if rect_contains(app.welcome.close_button_rect, col, row) {
        dismiss_welcome(app);
        return true;
    }

    if !rect_contains(app.welcome.window_rect, col, row) {
        return false;
    }

    let Some((row_idx, rect)) = app
        .welcome
        .row_rects
        .iter()
        .find(|(_, r)| rect_contains(*r, col, row))
        .copied()
    else {
        return true;
    };

    app.welcome.selected_row = row_idx;
    let rows = build_welcome_rows();
    let delta = if matches!(
        rows.get(row_idx),
        Some(WelcomeRow::StarterPreset | WelcomeRow::StarterColor | WelcomeRow::NerdFont)
    ) {
        let mid = rect.x + rect.width / 2;
        if col < mid { -1 } else { 1 }
    } else {
        0
    };
    apply_welcome_row(app, row_idx, delta);
    true
}

/// Renders the Welcome startup modal anchored inside `middle_area` so Top Title and Bottom
/// Status Line live previews remain visible behind it.
pub fn render_welcome_window(frame: &mut Frame<'_>, app: &mut WorkbenchApp, middle_area: Rect) {
    app.welcome.row_rects.clear();
    app.welcome.close_button_rect = Rect::default();

    if middle_area.width < 12 || middle_area.height < 5 {
        app.welcome.window_rect = Rect::default();
        return;
    }

    let rows = build_welcome_rows();
    let has_feedback = app.welcome.hook_feedback.is_some();
    let total_rows = rows.len() + usize::from(has_feedback);
    app.welcome.last_row_count = total_rows;

    let width = if middle_area.width < 70 {
        middle_area.width
    } else {
        middle_area.width.saturating_sub(4).min(78)
    };
    let margin_y = u16::from(middle_area.height >= 16);
    let desired_h = u16::try_from(total_rows)
        .unwrap_or(u16::MAX)
        .saturating_add(2);
    let max_h = middle_area
        .height
        .saturating_sub(margin_y.saturating_mul(2));
    let height = desired_h.min(max_h).max(middle_area.height.min(6));
    let x = middle_area
        .x
        .saturating_add(middle_area.width.saturating_sub(width) / 2);
    let y = middle_area
        .y
        .saturating_add(middle_area.height.saturating_sub(height) / 2);
    let window_rect = Rect {
        x,
        y,
        width,
        height,
    };
    app.welcome.window_rect = window_rect;

    frame.render_widget(Clear, window_rect);

    let title = if window_rect.width >= 44 {
        " Welcome to agy-statusline "
    } else {
        " Welcome "
    };
    let block = rounded_block(
        title,
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    );
    let inner = block.inner(window_rect);
    frame.render_widget(block, window_rect);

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
        app.welcome.close_button_rect = close_rect;
        frame.render_widget(Paragraph::new(close_span), close_rect);
    }

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let vis_rows = usize::from(inner.height);
    app.welcome.last_visible_rows = vis_rows;
    ensure_welcome_visible(app, rows.len());

    let layouts = welcome_layout_presets();
    let colors = builtin_color_presets();
    let start = app.welcome.scroll_offset;
    let end = (start + vis_rows).min(rows.len());

    for (offset, row_idx) in (start..end).enumerate() {
        let row_y = inner.y.saturating_add(u16::try_from(offset).unwrap_or(0));
        let row_rect = Rect {
            x: inner.x,
            y: row_y,
            width: inner.width,
            height: 1,
        };
        let row = &rows[row_idx];
        if row.is_interactive() {
            app.welcome.row_rects.push((row_idx, row_rect));
        }

        let selected = row_idx == app.welcome.selected_row;
        let line = format_welcome_row(row, app, &layouts, &colors, selected, row_rect.width);
        if selected {
            frame.render_widget(
                Paragraph::new(selected_row_line(line, row_rect.width, app.icons())),
                row_rect,
            );
        } else {
            frame.render_widget(Paragraph::new(line), row_rect);
        }
    }

    let used_rows = end.saturating_sub(start);
    if let Some(ref feedback) = app.welcome.hook_feedback
        && used_rows < vis_rows
    {
        let fb_rect = Rect {
            x: inner.x,
            y: inner
                .y
                .saturating_add(u16::try_from(used_rows).unwrap_or(0)),
            width: inner.width,
            height: 1,
        };
        frame.render_widget(
            Paragraph::new(Span::styled(
                format!("  {feedback}"),
                Style::default().fg(Color::Yellow),
            )),
            fb_rect,
        );
    }
}

fn format_welcome_row(
    row: &WelcomeRow,
    app: &WorkbenchApp,
    layouts: &[Preset],
    colors: &[Preset],
    selected: bool,
    row_width: u16,
) -> Line<'static> {
    let icons = app.icons();
    let prefix = icons.row_prefix(selected);
    let key_style = Style::default().fg(Color::Gray);
    let val_style = Style::default()
        .fg(Color::White)
        .add_modifier(Modifier::BOLD);

    match row {
        WelcomeRow::IntroHeader(text) => Line::from(Span::styled(
            (*text).to_owned(),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )),
        WelcomeRow::IntroNote(text) => Line::from(Span::styled(
            (*text).to_owned(),
            Style::default().fg(Color::Gray),
        )),
        WelcomeRow::StarterPreset => {
            let preset_label = if app.welcome.selected_preset_idx == 0 {
                "Keep Current".to_owned()
            } else {
                layouts
                    .get(app.welcome.selected_preset_idx - 1)
                    .map_or_else(|| "Keep Current".to_owned(), |p| p.name.clone())
            };
            let (pill_fg, pill_bg) = if selected {
                (Color::Black, Color::Cyan)
            } else {
                (Color::White, Color::DarkGray)
            };
            let control_spans = soft_pill_spans_on_bg(
                &stepper_text(&preset_label),
                pill_fg,
                pill_bg,
                selected,
                true,
                selected.then_some(Color::DarkGray),
                icons,
            );
            split_form_row_line(
                prefix,
                "Starter Preset",
                key_style,
                control_spans,
                row_width,
                selected,
                icons,
            )
            .0
        }
        WelcomeRow::StarterColor => {
            let chosen = app
                .welcome
                .selected_color_idx
                .checked_sub(1)
                .and_then(|idx| colors.get(idx));
            let color_label = chosen.map_or_else(|| "Keep Current".to_owned(), |p| p.name.clone());
            let (pill_fg, pill_bg) = if selected {
                (Color::Black, Color::Cyan)
            } else {
                (Color::White, Color::DarkGray)
            };
            let mut control_spans = soft_pill_spans_on_bg(
                &stepper_text(&color_label),
                pill_fg,
                pill_bg,
                selected,
                true,
                selected.then_some(Color::DarkGray),
                icons,
            );
            if let Some(palette) = chosen.and_then(|p| p.visual_globals.palette.as_ref()) {
                let level = app.resolved_color_level();
                let dots = [
                    palette.fg,
                    palette
                        .widgets
                        .get(widget_ids::CWD)
                        .copied()
                        .or(palette.info),
                    palette
                        .widgets
                        .get(widget_ids::GIT_STATUS)
                        .copied()
                        .or(palette.success),
                    palette
                        .widgets
                        .get(widget_ids::MODEL)
                        .copied()
                        .or(palette.warning),
                    palette
                        .widgets
                        .get(widget_ids::QUOTA)
                        .copied()
                        .or(palette.critical),
                ];
                control_spans.push(Span::raw(" "));
                for color_opt in dots {
                    let style = color_opt
                        .and_then(|c| color_spec_to_ratatui(c, level))
                        .map_or_else(Style::default, |fg| Style::default().fg(fg));
                    control_spans.push(Span::styled(icons.swatch_dot.to_owned(), style));
                }
            }
            split_form_row_line(
                prefix,
                "Starter Color",
                key_style,
                control_spans,
                row_width,
                selected,
                icons,
            )
            .0
        }
        WelcomeRow::NerdFont => {
            let mode = match app.effective_preview_config().globals.nerd_font {
                NerdFontMode::Auto => "Auto",
                NerdFontMode::On => "On",
                NerdFontMode::Off => "Off",
            };
            split_form_row_line(
                prefix,
                "Nerd Font",
                key_style,
                vec![Span::styled(stepper_text(mode), val_style)],
                row_width,
                selected,
                icons,
            )
            .0
        }
        WelcomeRow::DragAndDrop => format_switch_row(
            prefix,
            icons,
            app.welcome.drag_and_drop,
            "Enable experimental mouse drag-and-drop",
            key_style,
            row_width,
            selected,
        ),
        WelcomeRow::DragCaveat(note) => Line::from(Span::styled(
            format!("  {note}"),
            Style::default().fg(Color::DarkGray),
        )),
        WelcomeRow::HookStatusLine => format_hook_switch_row(
            prefix,
            icons,
            app.welcome.status_line_hook_installed,
            "Install agy statusLine hook",
            key_style,
            row_width,
            selected,
        ),
        WelcomeRow::HookTitle => format_hook_switch_row(
            prefix,
            icons,
            app.welcome.title_hook_installed,
            "Install agy title hook",
            key_style,
            row_width,
            selected,
        ),
        WelcomeRow::DontShowAgain => format_switch_row(
            prefix,
            icons,
            app.welcome.dont_show_again,
            "Don't show again",
            key_style,
            row_width,
            selected,
        ),
        WelcomeRow::StartEditing => {
            let mut spans = vec![Span::styled(prefix.to_owned(), key_style)];
            spans.extend(action_button_slot_spans(
                "\u{2713} Start Editing",
                selected,
                Color::Green,
                true,
                Color::Black,
                Color::Green,
                Some(Color::DarkGray),
                false,
                icons,
            ));
            Line::from(spans)
        }
    }
}

fn format_switch_row(
    prefix: &str,
    icons: TuiIcons,
    on: bool,
    label: &str,
    key_style: Style,
    row_width: u16,
    selected: bool,
) -> Line<'static> {
    split_form_row_line(
        prefix,
        label,
        key_style,
        semantic_switch_spans(on, "On", "Off", icons),
        row_width,
        selected,
        icons,
    )
    .0
}

fn format_hook_switch_row(
    prefix: &str,
    icons: TuiIcons,
    state: Option<bool>,
    label: &str,
    key_style: Style,
    row_width: u16,
    selected: bool,
) -> Line<'static> {
    let mut control_spans = Vec::new();
    match state {
        Some(on) => control_spans.extend(semantic_switch_spans(on, "On", "Off", icons)),
        None => {
            control_spans.extend(semantic_switch_spans(false, "On", "Off", icons));
            control_spans.push(Span::styled(
                " (host path unavailable)",
                Style::default().fg(Color::DarkGray),
            ));
        }
    }
    split_form_row_line(
        prefix,
        label,
        key_style,
        control_spans,
        row_width,
        selected,
        icons,
    )
    .0
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;
    use crate::cli::CliEnv;
    use crate::config::{Config, ConfigDiagnostic, ConfigDiagnosticKind, load_config};
    use crate::render::RenderOptions;

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let id = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy-statusline-welcome-{label}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn welcome_opens_on_startup_with_unchecked_dismiss_and_persists_suppression() {
        let dir = temp_dir("persist");
        let cfg_path = dir.join("settings.json");
        let env = CliEnv::default()
            .with_var("HOME", dir.to_string_lossy().as_ref())
            .with_var("USERPROFILE", dir.to_string_lossy().as_ref())
            .with_var("TERM", "xterm-256color");

        let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
        assert!(app.welcome.open);
        assert!(!app.welcome.dont_show_again);

        // Select starter preset 2 ("Minimal") -> stages live preview without mutating working config.
        let rows = build_welcome_rows();
        let preset_idx = rows
            .iter()
            .position(|r| matches!(r, WelcomeRow::StarterPreset))
            .unwrap();
        let dismiss_idx = rows
            .iter()
            .position(|r| matches!(r, WelcomeRow::DontShowAgain))
            .unwrap();
        let start_idx = rows
            .iter()
            .position(|r| matches!(r, WelcomeRow::StartEditing))
            .unwrap();

        let original_cfg = app.config.clone();
        apply_welcome_row(&mut app, preset_idx, 1); // 1 = Default
        apply_welcome_row(&mut app, preset_idx, 1); // 2 = Minimal
        assert!(app.welcome.staged_preview.is_some());
        assert_eq!(app.config, original_cfg);
        assert_ne!(app.effective_preview_config(), &original_cfg);

        // Check "Don't show again" and click [Start Editing].
        apply_welcome_row(&mut app, dismiss_idx, 0);
        assert!(app.welcome.dont_show_again);
        apply_welcome_row(&mut app, start_idx, 0);

        assert!(!app.welcome.open);
        assert!(app.welcome.staged_preview.is_none());
        assert!(app.prefs().welcome_dismissed);
        assert!(app.is_dirty()); // Chosen starter preset stays dirty & undoable until Ctrl+S.
        assert!(app.undo());
        assert_eq!(app.config.lines, original_cfg.lines);
        assert!(app.prefs().welcome_dismissed);

        // Relaunching from the same config path skips Welcome because welcome_dismissed was saved.
        let reloaded = load_config(&cfg_path);
        assert!(WorkbenchPrefs::from_config(&reloaded.config).welcome_dismissed);
        let relaunched = WorkbenchApp::from_env(Some(&cfg_path), &env);
        assert!(!relaunched.welcome.open);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn degraded_config_suppresses_welcome_on_startup() {
        let app = WorkbenchApp::new(
            Config::default(),
            None,
            ConfigStatus::Degraded(ConfigDiagnostic {
                path: PathBuf::from("/tmp/bad.json"),
                kind: ConfigDiagnosticKind::ParseError,
                message: "bad json".to_owned(),
                requires_overwrite_confirmation: true,
                piped_badge: "[!CFG]",
            }),
            RenderOptions::default(),
        );
        assert!(!app.welcome.open);
    }

    #[test]
    fn toggling_installed_disabled_hook_in_welcome_reenables_then_uninstalls() {
        use serde_json::{Value, json};

        let dir = temp_dir("disabled-hook-toggle");
        let cfg_path = dir
            .join(".config")
            .join("agy-statusline")
            .join("settings.json");
        let host_dir = dir.join(".gemini").join("antigravity-cli");
        let host_settings_path = host_dir.join("settings.json");
        fs::create_dir_all(&host_dir).expect("create host dir");
        fs::write(
            &host_settings_path,
            serde_json::to_string_pretty(&json!({
                "statusLine": {
                    "type": "command",
                    "command": "agy-statusline",
                    "enabled": false,
                    "padding": 2,
                    "stack_with_default": true
                }
            }))
            .expect("serialize host settings"),
        )
        .expect("write host settings");

        let env = CliEnv::default()
            .with_var("HOME", dir.to_string_lossy().as_ref())
            .with_var("USERPROFILE", dir.to_string_lossy().as_ref())
            .with_var("TERM", "xterm-256color");

        let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
        assert!(app.welcome.open);
        // Disabled hook renders switch OFF.
        assert_eq!(app.welcome.status_line_hook_installed, Some(false));

        let rows = build_welcome_rows();
        let sl_idx = rows
            .iter()
            .position(|r| matches!(r, WelcomeRow::HookStatusLine))
            .unwrap();

        // First toggle re-enables the disabled hook while preserving padding/stack_with_default.
        apply_welcome_row(&mut app, sl_idx, 0);
        assert_eq!(app.welcome.status_line_hook_installed, Some(true));
        let enabled_json: Value =
            serde_json::from_str(&fs::read_to_string(&host_settings_path).unwrap()).unwrap();
        assert_eq!(enabled_json["statusLine"]["enabled"], json!(true));
        assert_eq!(enabled_json["statusLine"]["padding"], json!(2));
        assert_eq!(
            enabled_json["statusLine"]["stack_with_default"],
            json!(true)
        );

        // Second toggle uninstalls the enabled hook cleanly.
        apply_welcome_row(&mut app, sl_idx, 0);
        assert_eq!(app.welcome.status_line_hook_installed, Some(false));
        let removed_json: Value =
            serde_json::from_str(&fs::read_to_string(&host_settings_path).unwrap()).unwrap();
        assert!(removed_json.get("statusLine").is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn welcome_renders_rounded_frame_soft_pills_stepper_and_semantic_switches() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = WorkbenchApp::new(
            Config::default(),
            None,
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        );
        app.welcome.open = true;
        app.welcome.drag_and_drop = true;
        app.welcome.status_line_hook_installed = Some(true);
        app.welcome.title_hook_installed = Some(false);

        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).expect("create TestBackend");
        terminal
            .draw(|frame| {
                let area = frame.area();
                render_welcome_window(frame, &mut app, area);
            })
            .expect("draw welcome utf8");

        let buf = terminal.backend().buffer();
        let win = app.welcome.window_rect;
        assert_eq!(buf[(win.x, win.y)].symbol(), "╭");
        assert_eq!(buf[(win.right() - 1, win.y)].symbol(), "╮");
        assert_eq!(buf[(win.x, win.bottom() - 1)].symbol(), "╰");
        assert_eq!(buf[(win.right() - 1, win.bottom() - 1)].symbol(), "╯");

        let close_rect = app.welcome.close_button_rect;
        let close_text: String = (close_rect.x..close_rect.right())
            .map(|x| buf[(x, close_rect.y)].symbol())
            .collect();
        assert_eq!(close_text, "( × Close )");

        let text: String = (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("Welcome to agy-statusline"));
        assert!(text.contains("‹ Keep Current ›"));
        assert!(text.contains("Nerd Font") && text.contains("‹ Auto ›"));
        assert!(!text.contains("Nerd Font:"));
        assert!(
            text.contains("Enable experimental mouse drag-and-drop") && text.contains("(─●) On")
        );
        assert!(text.contains("Install agy statusLine hook") && text.contains("(─●) On"));
        assert!(text.contains("Install agy title hook") && text.contains("(○─) Off"));
        assert!(text.contains("Don't show again") && text.contains("(○─) Off"));
        assert!(text.contains("( ✓ Start Editing )"));

        // Nerd Font ON uses BMP PUA toggle glyphs, tight rounded-capped selector pills with cap_bg = DarkGray,
        // right-capped selected rows, and tight rounded-capped Start Editing pill when selected.
        app.config.globals.nerd_font = NerdFontMode::On;
        terminal
            .draw(|frame| {
                let area = frame.area();
                render_welcome_window(frame, &mut app, area);
            })
            .expect("draw welcome nerd font");
        let nf_buf = terminal.backend().buffer();
        let nf_text: String = (0..nf_buf.area.height)
            .map(|y| {
                (0..nf_buf.area.width)
                    .map(|x| nf_buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(nf_text.contains("\u{f205} On"));
        assert!(nf_text.contains("\u{f204} Off"));
        assert!(nf_text.contains("\u{e0b6}‹ Keep Current ›\u{e0b4}"));

        // Selected StarterPreset row has right-cap U+E0B4 and nested Cyan pill with cap_bg = DarkGray.
        let sel_rect = app
            .welcome
            .row_rects
            .iter()
            .find(|(idx, _)| *idx == app.welcome.selected_row)
            .expect("selected welcome rect")
            .1;
        assert_eq!(
            nf_buf[(sel_rect.right() - 1, sel_rect.y)].symbol(),
            "\u{e0b4}"
        );
        assert_eq!(
            nf_buf[(sel_rect.right() - 1, sel_rect.y)].fg,
            Color::DarkGray
        );
        assert_eq!(nf_buf[(sel_rect.right() - 1, sel_rect.y)].bg, Color::Reset);
        let saw_nested_cap = (sel_rect.x..sel_rect.right()).any(|x| {
            let c = &nf_buf[(x, sel_rect.y)];
            c.symbol() == "\u{e0b6}" && c.fg == Color::Cyan && c.bg == Color::DarkGray
        });
        assert!(
            saw_nested_cap,
            "expected nested Cyan pill left cap with cap_bg = DarkGray"
        );

        // Selecting StartEditing renders tight green rounded-capped pill without parentheses.
        let start_idx = build_welcome_rows()
            .iter()
            .position(|r| matches!(r, WelcomeRow::StartEditing))
            .unwrap();
        app.welcome.selected_row = start_idx;
        terminal
            .draw(|frame| {
                let area = frame.area();
                render_welcome_window(frame, &mut app, area);
            })
            .expect("draw welcome start editing selected");
        let start_buf = terminal.backend().buffer();
        let start_rect = app
            .welcome
            .row_rects
            .iter()
            .find(|(idx, _)| *idx == start_idx)
            .expect("start editing rect")
            .1;
        let start_row_text: String = (start_rect.x..start_rect.right())
            .map(|x| start_buf[(x, start_rect.y)].symbol())
            .collect();
        assert!(start_row_text.contains("\u{e0b6}\u{2713} Start Editing\u{e0b4}"));
        assert!(!start_row_text.contains("( \u{2713} Start Editing )"));
    }
}
