//! `[Themes]` tab (`F4`) powered by `PresetCatalog` with non-destructive live preview.

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use crate::config::{
    LOCAL_METADATA_KEY, Preset, PresetApplyResult, PresetSource, apply_preset, list_presets,
};
use crate::tui::app::{ThemeApplyMode, WorkbenchApp};
use crate::tui::interaction::rect_contains;

/// Applies `preset` onto `current` using `mode` while preserving `_local` metadata.
#[must_use]
pub fn apply_preset_preserving_local(
    current: &crate::config::Config,
    preset: &Preset,
    mode: ThemeApplyMode,
) -> PresetApplyResult {
    let mut result = apply_preset(current, preset, mode.to_options());
    if let Some(local) = current.extra.get(LOCAL_METADATA_KEY) {
        result
            .config
            .extra
            .insert(LOCAL_METADATA_KEY.to_owned(), local.clone());
    }
    result
}

/// Reloads the preset catalog from `app.presets_dir` and clamps selection.
pub fn reload_themes_catalog(app: &mut WorkbenchApp) {
    app.themes.catalog = list_presets(app.presets_dir.as_deref());
    let len = app.themes.catalog.presets.len();
    if len == 0 {
        app.themes.selected_preset = 0;
        app.themes.scroll_offset = 0;
        app.themes.staged_preview = None;
    } else if app.themes.selected_preset >= len {
        app.themes.selected_preset = len - 1;
    }
}

/// Stages a non-destructive live preview for `preset_idx` without mutating `app.config` or history.
pub fn stage_theme_preview(app: &mut WorkbenchApp, preset_idx: usize) {
    let Some(preset) = app.themes.catalog.presets.get(preset_idx).cloned() else {
        app.themes.staged_preview = None;
        return;
    };
    let result = apply_preset_preserving_local(&app.config, &preset, app.themes.apply_mode);
    app.themes.staged_preview = Some((preset.name, result.config));
}

/// Commits the highlighted preset onto `app.config` via undoable `mutate_config`, clears the
/// `[PREVIEW: ...]` badge, and surfaces any [`PresetNotice`].
pub fn apply_selected_theme(app: &mut WorkbenchApp) -> bool {
    let Some(preset) = app
        .themes
        .catalog
        .presets
        .get(app.themes.selected_preset)
        .cloned()
    else {
        return false;
    };
    let result = apply_preset_preserving_local(&app.config, &preset, app.themes.apply_mode);
    let changed = app.mutate_config(|cfg| *cfg = result.config);
    app.themes.staged_preview = None;

    if result.notices.is_empty() {
        app.themes.last_notice = None;
        app.status_message = Some(format!(
            "Applied theme '{}' ({})",
            preset.name,
            app.themes.apply_mode.label()
        ));
    } else {
        let joined = result
            .notices
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ");
        app.themes.last_notice = Some(joined.clone());
        app.status_message = Some(joined);
    }
    changed
}

/// Clears any staged theme preview and restores `&app.config` in the live preview bars.
pub fn revert_theme_preview(app: &mut WorkbenchApp) {
    app.themes.staged_preview = None;
    app.themes.hovered_preset = None;
    app.status_message = Some("Reverted staged theme preview.".to_owned());
}

/// Moves the highlighted preset selection by `delta` and stages its live preview.
pub fn move_theme_selection(app: &mut WorkbenchApp, delta: isize) {
    let len = app.themes.catalog.presets.len();
    if len == 0 {
        app.themes.selected_preset = 0;
        app.themes.scroll_offset = 0;
        app.themes.staged_preview = None;
        return;
    }
    let cur = app.themes.selected_preset.min(len - 1);
    let next = if delta >= 0 {
        cur.saturating_add(delta.unsigned_abs()).min(len - 1)
    } else {
        cur.saturating_sub(delta.unsigned_abs())
    };
    app.themes.selected_preset = next;
    ensure_theme_visible(app);
    stage_theme_preview(app, next);
}

fn ensure_theme_visible(app: &mut WorkbenchApp) {
    let total = app.themes.catalog.presets.len();
    let vis = app.themes.last_visible_rows.max(1);
    if total == 0 {
        app.themes.scroll_offset = 0;
        return;
    }
    if app.themes.selected_preset < app.themes.scroll_offset {
        app.themes.scroll_offset = app.themes.selected_preset;
    } else if app.themes.selected_preset >= app.themes.scroll_offset + vis {
        app.themes.scroll_offset = app.themes.selected_preset + 1 - vis;
    }
    let max_scroll = total.saturating_sub(vis);
    if app.themes.scroll_offset > max_scroll {
        app.themes.scroll_offset = max_scroll;
    }
}

/// Cycles `app.themes.apply_mode` and updates the staged live preview if active.
pub fn cycle_theme_apply_mode(app: &mut WorkbenchApp, delta: isize) {
    app.themes.apply_mode = if delta < 0 {
        app.themes.apply_mode.prev()
    } else {
        app.themes.apply_mode.next()
    };
    stage_theme_preview(app, app.themes.selected_preset);
}

/// Handles keyboard input when `[2] Main Pane` is focused on `WorkbenchTab::Themes`.
pub fn handle_themes_key(app: &mut WorkbenchApp, code: KeyCode) {
    match code {
        KeyCode::Up | KeyCode::Char('k') => move_theme_selection(app, -1),
        KeyCode::Down | KeyCode::Char('j') => move_theme_selection(app, 1),
        KeyCode::Home | KeyCode::Char('g') => {
            app.themes.selected_preset = 0;
            app.themes.scroll_offset = 0;
            stage_theme_preview(app, 0);
        }
        KeyCode::End | KeyCode::Char('G') => {
            let last = app.themes.catalog.presets.len().saturating_sub(1);
            app.themes.selected_preset = last;
            ensure_theme_visible(app);
            stage_theme_preview(app, last);
        }
        KeyCode::Left | KeyCode::Char('h') => cycle_theme_apply_mode(app, -1),
        KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('s') => cycle_theme_apply_mode(app, 1),
        KeyCode::Enter | KeyCode::Char('a') => {
            apply_selected_theme(app);
        }
        KeyCode::Char('r') => revert_theme_preview(app),
        KeyCode::Char('R') => {
            reload_themes_catalog(app);
            stage_theme_preview(app, app.themes.selected_preset);
        }
        KeyCode::Char(' ') => stage_theme_preview(app, app.themes.selected_preset),
        _ => {}
    }
}

/// Updates hover-to-preview when pointer moves over a preset row in `[Themes]`.
pub fn handle_themes_hover(app: &mut WorkbenchApp, col: u16, row: u16) -> bool {
    if let Some((idx, _)) = app
        .themes
        .preset_rects
        .iter()
        .find(|(_, r)| rect_contains(*r, col, row))
        .copied()
    {
        if app.themes.hovered_preset != Some(idx) || app.themes.selected_preset != idx {
            app.themes.hovered_preset = Some(idx);
            app.themes.selected_preset = idx;
            stage_theme_preview(app, idx);
        }
        return true;
    }
    app.themes.hovered_preset = None;
    false
}

/// Handles left mouse clicks inside the `[Themes]` main pane.
pub fn handle_themes_click(app: &mut WorkbenchApp, col: u16, row: u16) -> bool {
    for &(mode, rect) in &app.themes.scope_rects {
        if rect_contains(rect, col, row) {
            app.themes.apply_mode = mode;
            stage_theme_preview(app, app.themes.selected_preset);
            return true;
        }
    }
    if rect_contains(app.themes.apply_button_rect, col, row) {
        apply_selected_theme(app);
        return true;
    }
    if rect_contains(app.themes.revert_button_rect, col, row) {
        revert_theme_preview(app);
        return true;
    }
    if rect_contains(app.themes.reload_button_rect, col, row) {
        reload_themes_catalog(app);
        stage_theme_preview(app, app.themes.selected_preset);
        return true;
    }
    if let Some((idx, _)) = app
        .themes
        .preset_rects
        .iter()
        .find(|(_, r)| rect_contains(*r, col, row))
        .copied()
    {
        app.themes.selected_preset = idx;
        stage_theme_preview(app, idx);
        return true;
    }
    false
}

/// Renders the `[Themes]` preset browser inside `[2] Main Pane`.
pub fn render_themes_pane(frame: &mut Frame<'_>, app: &mut WorkbenchApp, area: Rect) {
    app.themes.preset_rects.clear();
    app.themes.scope_rects.clear();
    app.themes.apply_button_rect = Rect::default();
    app.themes.revert_button_rect = Rect::default();
    app.themes.reload_button_rect = Rect::default();

    if area.width < 8 || area.height < 3 {
        return;
    }

    // Row 0: Scope selector
    let scope_row = Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: 1,
    };
    render_scope_row(frame, app, scope_row);

    // Row 1: Action buttons
    let action_row = Rect {
        x: area.x,
        y: area.y.saturating_add(1),
        width: area.width,
        height: 1,
    };
    render_action_row(frame, app, action_row);

    let mut next_y = area.y.saturating_add(2);
    let mut remaining_h = area.height.saturating_sub(2);

    // Optional PresetDiagnostic warning strip (when user presets contain malformed JSON).
    let icons = app.icons();
    if !app.themes.catalog.diagnostics.is_empty() && remaining_h >= 2 {
        let diag_count = app.themes.catalog.diagnostics.len();
        let first = &app.themes.catalog.diagnostics[0];
        let name = first
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .map_or_else(|| first.path.display().to_string(), str::to_owned);
        let diag_rect = Rect {
            x: area.x,
            y: next_y,
            width: area.width,
            height: 1,
        };
        frame.render_widget(
            Paragraph::new(Span::styled(
                format!(
                    "{} ({diag_count} diagnostic): {name}: {}",
                    icons.status_warn, first.message
                ),
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )),
            diag_rect,
        );
        next_y = next_y.saturating_add(1);
        remaining_h = remaining_h.saturating_sub(1);
    }

    if remaining_h == 0 {
        return;
    }

    // Reserve 1 bottom info line if space permits.
    let reserve_info = usize::from(remaining_h >= 4);
    let list_h = usize::from(remaining_h).saturating_sub(reserve_info).max(1);
    app.themes.last_visible_rows = list_h;
    ensure_theme_visible(app);

    let presets = &app.themes.catalog.presets;
    let start = app.themes.scroll_offset;
    let end = (start + list_h).min(presets.len());

    for (offset, idx) in (start..end).enumerate() {
        let row_y = next_y.saturating_add(u16::try_from(offset).unwrap_or(0));
        let row_rect = Rect {
            x: area.x,
            y: row_y,
            width: area.width,
            height: 1,
        };
        app.themes.preset_rects.push((idx, row_rect));

        let preset = &presets[idx];
        let selected = idx == app.themes.selected_preset;
        let hovered = app.themes.hovered_preset == Some(idx);
        let source_tag = match preset.source {
            PresetSource::BuiltIn => "Built-in",
            PresetSource::User { .. } => "User",
        };
        let prefix = icons.row_prefix(selected);
        let tags = if preset.tags.is_empty() {
            String::new()
        } else {
            format!(" [{}]", preset.tags.join(", "))
        };
        let line = Line::from(vec![
            Span::styled(
                prefix.to_owned(),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("[{source_tag}] "),
                Style::default().fg(match preset.source {
                    PresetSource::BuiltIn => Color::DarkGray,
                    PresetSource::User { .. } => Color::Yellow,
                }),
            ),
            Span::styled(
                preset.name.clone(),
                Style::default().fg(Color::White).add_modifier(if selected {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
            ),
            Span::styled(
                format!(" ({}){tags}", preset.id),
                Style::default().fg(Color::Gray),
            ),
        ]);
        let style = if selected {
            Style::default().bg(Color::DarkGray)
        } else if hovered {
            Style::default().bg(Color::Black)
        } else {
            Style::default()
        };
        frame.render_widget(Paragraph::new(line).style(style), row_rect);
    }

    if reserve_info > 0 {
        let info_y = next_y.saturating_add(u16::try_from(list_h).unwrap_or(0));
        let info_rect = Rect {
            x: area.x,
            y: info_y,
            width: area.width,
            height: 1,
        };
        let info_text = if let Some(ref notice) = app.themes.last_notice {
            format!("Notice: {notice}")
        } else if let Some(preset) = presets.get(app.themes.selected_preset) {
            preset.description.clone()
        } else {
            "No presets available.".to_owned()
        };
        frame.render_widget(
            Paragraph::new(Span::styled(info_text, Style::default().fg(Color::Gray))),
            info_rect,
        );
    }
}

fn render_scope_row(frame: &mut Frame<'_>, app: &mut WorkbenchApp, row: Rect) {
    let mut cursor = row.x;
    let right = row.right();
    let label = "Scope: ";
    let label_w = u16::try_from(label.len()).unwrap_or(7).min(row.width);
    frame.render_widget(
        Paragraph::new(Span::styled(label, Style::default().fg(Color::DarkGray))),
        Rect {
            x: cursor,
            y: row.y,
            width: label_w,
            height: 1,
        },
    );
    cursor = cursor.saturating_add(label_w);

    for &mode in ThemeApplyMode::ALL {
        let btn_text = format!("[{}]", mode.label());
        let btn_w = u16::try_from(btn_text.len())
            .unwrap_or(0)
            .min(right.saturating_sub(cursor));
        if btn_w == 0 {
            break;
        }
        let rect = Rect {
            x: cursor,
            y: row.y,
            width: btn_w,
            height: 1,
        };
        app.themes.scope_rects.push((mode, rect));
        let active = mode == app.themes.apply_mode;
        let style = if active {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };
        frame.render_widget(Paragraph::new(Span::styled(btn_text, style)), rect);
        cursor = cursor.saturating_add(btn_w).saturating_add(1).min(right);
    }
}

fn render_action_row(frame: &mut Frame<'_>, app: &mut WorkbenchApp, row: Rect) {
    let mut cursor = row.x;
    let right = row.right();
    let buttons = [
        ("[Apply (Enter)]", Color::Green, 0usize),
        ("[Revert (r)]", Color::Yellow, 1usize),
        ("[Reload (R)]", Color::Cyan, 2usize),
    ];

    for (label, color, kind) in buttons {
        let w = u16::try_from(label.len())
            .unwrap_or(0)
            .min(right.saturating_sub(cursor));
        if w == 0 {
            break;
        }
        let rect = Rect {
            x: cursor,
            y: row.y,
            width: w,
            height: 1,
        };
        match kind {
            0 => app.themes.apply_button_rect = rect,
            1 => app.themes.revert_button_rect = rect,
            _ => app.themes.reload_button_rect = rect,
        }
        frame.render_widget(
            Paragraph::new(Span::styled(
                label,
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            )),
            rect,
        );
        cursor = cursor.saturating_add(w).saturating_add(1).min(right);
    }
}

/// Renders detailed metadata and `PresetDiagnostic` warnings in the `[3]` side pane when split.
pub fn render_themes_details(frame: &mut Frame<'_>, app: &WorkbenchApp, area: Rect) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let mut lines = Vec::new();
    if let Some(preset) = app.themes.catalog.presets.get(app.themes.selected_preset) {
        lines.push(Line::from(Span::styled(
            format!("Preset: {} ({})", preset.name, preset.id),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )));
        let src_str = match &preset.source {
            PresetSource::BuiltIn => "Built-in".to_owned(),
            PresetSource::User { path } => format!("User ({})", path.display()),
        };
        lines.push(Line::from(format!("Source: {src_str}")));
        lines.push(Line::from(format!("Lines: {}", preset.lines.len())));
        lines.push(Line::from(format!(
            "Paired Title: {}",
            if preset.title.is_some() { "Yes" } else { "No" }
        )));
        lines.push(Line::from(format!(
            "Scope: {}",
            app.themes.apply_mode.label()
        )));
        lines.push(Line::from(String::new()));
        lines.push(Line::from(preset.description.clone()));
    } else {
        lines.push(Line::from("No preset selected."));
    }

    if let Some(ref notice) = app.themes.last_notice {
        lines.push(Line::from(String::new()));
        lines.push(Line::from(Span::styled(
            format!("Notice: {notice}"),
            Style::default().fg(Color::Yellow),
        )));
    }

    if !app.themes.catalog.diagnostics.is_empty() {
        lines.push(Line::from(String::new()));
        lines.push(Line::from(Span::styled(
            "Preset Diagnostics:",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )));
        for diag in &app.themes.catalog.diagnostics {
            lines.push(Line::from(Span::styled(
                format!("- {diag}"),
                Style::default().fg(Color::Yellow),
            )));
        }
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;
    use crate::config::{Config, ConfigStatus};
    use crate::host::CommandEnv;
    use crate::render::RenderOptions;
    use crate::tui::app::{WorkbenchPrefs, WorkbenchTab};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let id = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy-statusline-themes-{label}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn test_app_with_dir(dir: &std::path::Path) -> WorkbenchApp {
        let presets_dir = dir.join("presets");
        fs::create_dir_all(&presets_dir).expect("create presets dir");
        let mut cfg = Config::default();
        WorkbenchPrefs {
            welcome_dismissed: true,
            ..WorkbenchPrefs::default()
        }
        .write_to_config(&mut cfg);
        let mut app = WorkbenchApp::new(
            cfg,
            Some(dir.join("settings.json")),
            ConfigStatus::Healthy,
            RenderOptions::default(),
        );
        app = app.with_host_paths(
            None,
            None,
            Some(presets_dir),
            CommandEnv {
                path_env: None,
                current_exe: None,
                is_windows: false,
            },
            None,
        );
        app
    }

    #[test]
    fn preview_is_non_destructive_and_auto_reverts_on_tab_leave() {
        let dir = temp_dir("preview-revert");
        let mut app = test_app_with_dir(&dir);
        let original = app.config.clone();

        app.set_tab(WorkbenchTab::Themes);
        stage_theme_preview(&mut app, 1); // Minimal
        assert!(app.themes.staged_preview.is_some());
        assert!(app.preview_badge().unwrap().contains("[PREVIEW:"));
        assert_eq!(app.config, original);
        assert!(!app.is_dirty());

        app.set_tab(WorkbenchTab::StatusLine);
        assert!(app.themes.staged_preview.is_none());
        assert!(app.preview_badge().is_none());
        assert_eq!(app.effective_preview_config(), &original);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_theme_preserves_local_prefs_and_is_undoable() {
        let dir = temp_dir("apply-undo");
        let mut app = test_app_with_dir(&dir);
        let original_lines = app.config.lines.clone();

        app.set_tab(WorkbenchTab::Themes);
        app.themes.selected_preset = 1; // Minimal
        app.themes.apply_mode = ThemeApplyMode::Full;
        assert!(apply_selected_theme(&mut app));

        assert!(app.themes.staged_preview.is_none());
        assert!(app.preview_badge().is_none());
        assert!(app.prefs().welcome_dismissed);
        assert_ne!(app.config.lines, original_lines);
        assert!(app.undo());
        assert_eq!(app.config.lines, original_lines);
        assert!(app.prefs().welcome_dismissed);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_user_preset_surfaces_non_fatal_diagnostic() {
        let dir = temp_dir("malformed-preset");
        let presets_dir = dir.join("presets");
        fs::create_dir_all(&presets_dir).expect("create presets dir");
        fs::write(presets_dir.join("broken.json"), "{invalid json").expect("write bad preset");

        let app = test_app_with_dir(&dir);
        assert!(!app.themes.catalog.presets.is_empty());
        assert_eq!(app.themes.catalog.diagnostics.len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }
}
