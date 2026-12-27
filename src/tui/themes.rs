//! `[Themes]` tab (`F4`) powered by `PresetCatalog` with kind filters, 5-dot swatches, live
//! `Theme BG` toggle, and non-destructive live preview.

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use crate::config::{
    ColorSpec, LOCAL_METADATA_KEY, Preset, PresetApplyResult, PresetNotice, PresetSource,
    ThemeKind, ThemePalette, apply_preset, list_presets, widget_ids,
};
use crate::render::{ResolvedColorLevel, display_width_plain};
use crate::tui::app::{ThemeApplyMode, ThemeFilterKind, WorkbenchApp};
use crate::tui::icons::TuiIcons;
use crate::tui::interaction::rect_contains;
use crate::tui::render_bridge::color_spec_to_ratatui;
use crate::tui::style::{
    action_pill_span, section_divider_line, selected_row_line, semantic_switch_spans,
    soft_pill_spans, soft_pill_width,
};
use crate::tui::theme_dialogs::{open_theme_export_dialog, open_theme_import_dialog};

/// Applies `preset` onto `current` using `mode` while preserving `_local` metadata.
#[must_use]
pub fn apply_preset_preserving_local(
    current: &crate::config::Config,
    preset: &Preset,
    mode: ThemeApplyMode,
) -> PresetApplyResult {
    let mut result = apply_preset(current, preset, mode.to_options());
    if preset.kind == ThemeKind::Color {
        result
            .notices
            .retain(|n| !matches!(n, PresetNotice::TitlePreserved { .. }));
    }
    if let Some(local) = current.extra.get(LOCAL_METADATA_KEY) {
        result
            .config
            .extra
            .insert(LOCAL_METADATA_KEY.to_owned(), local.clone());
    }
    result
}

/// Returns canonical `app.themes.catalog.presets` indices matching `app.themes.filter_kind`.
#[must_use]
pub fn filtered_preset_indices(app: &WorkbenchApp) -> Vec<usize> {
    app.themes
        .catalog
        .presets
        .iter()
        .enumerate()
        .filter_map(|(idx, preset)| app.themes.filter_kind.matches(preset.kind).then_some(idx))
        .collect()
}

fn count_for_filter(app: &WorkbenchApp, filter: ThemeFilterKind) -> usize {
    app.themes
        .catalog
        .presets
        .iter()
        .filter(|preset| filter.matches(preset.kind))
        .count()
}

fn ensure_filtered_selection(app: &mut WorkbenchApp) {
    let filtered = filtered_preset_indices(app);
    if filtered.is_empty() {
        app.themes.selected_preset = 0;
        app.themes.scroll_offset = 0;
        return;
    }
    if !filtered.contains(&app.themes.selected_preset) {
        app.themes.selected_preset = filtered[0];
    }
    ensure_theme_visible(app);
}

/// Reloads the preset catalog from `app.presets_dir` and clamps selection within the active filter.
pub fn reload_themes_catalog(app: &mut WorkbenchApp) {
    app.themes.catalog = list_presets(app.presets_dir.as_deref());
    ensure_filtered_selection(app);
    if filtered_preset_indices(app).is_empty() {
        app.themes.staged_preview = None;
    }
}

/// Stages a non-destructive live preview for `preset_idx` without mutating `app.config` or history.
pub fn stage_theme_preview(app: &mut WorkbenchApp, preset_idx: usize) {
    let Some(preset) = app.themes.catalog.presets.get(preset_idx).cloned() else {
        app.themes.staged_preview = None;
        return;
    };
    let mut result = apply_preset_preserving_local(&app.config, &preset, app.themes.apply_mode);
    result.config.globals.use_theme_bg = app.config.globals.use_theme_bg;
    app.themes.staged_preview = Some((preset.name, result.config));
}

/// Sets `app.themes.filter_kind`, clamps selection to matching presets, and refreshes preview.
pub fn set_theme_filter(app: &mut WorkbenchApp, filter: ThemeFilterKind) {
    app.themes.filter_kind = filter;
    app.themes.hovered_preset = None;
    ensure_filtered_selection(app);
    if filtered_preset_indices(app).is_empty() {
        app.themes.staged_preview = None;
    } else {
        stage_theme_preview(app, app.themes.selected_preset);
    }
}

/// Cycles `app.themes.filter_kind` forward (`delta >= 0`) or backward (`delta < 0`).
pub fn cycle_theme_filter(app: &mut WorkbenchApp, delta: isize) {
    let next = if delta < 0 {
        app.themes.filter_kind.prev()
    } else {
        app.themes.filter_kind.next()
    };
    set_theme_filter(app, next);
}

/// Toggles `app.config.globals.use_theme_bg` via undoable `mutate_config` and refreshes any
/// active staged theme preview immediately.
pub fn toggle_theme_bg(app: &mut WorkbenchApp) -> bool {
    let changed = app.mutate_config(|cfg| {
        cfg.globals.use_theme_bg = !cfg.globals.use_theme_bg;
    });
    if changed {
        let mode_label = if app.config.globals.use_theme_bg {
            "Solid"
        } else {
            "Transparent"
        };
        app.status_message = Some(format!("Theme BG: {mode_label} (undoable with Ctrl+Z)"));
        if app.themes.staged_preview.is_some() {
            stage_theme_preview(app, app.themes.selected_preset);
        }
    }
    changed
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

/// Moves the highlighted preset selection by `delta` within the filtered list and stages preview.
pub fn move_theme_selection(app: &mut WorkbenchApp, delta: isize) {
    let filtered = filtered_preset_indices(app);
    if filtered.is_empty() {
        app.themes.selected_preset = 0;
        app.themes.scroll_offset = 0;
        app.themes.staged_preview = None;
        return;
    }
    let cur_pos = filtered
        .iter()
        .position(|&idx| idx == app.themes.selected_preset)
        .unwrap_or(0);
    let next_pos = if delta >= 0 {
        cur_pos
            .saturating_add(delta.unsigned_abs())
            .min(filtered.len() - 1)
    } else {
        cur_pos.saturating_sub(delta.unsigned_abs())
    };
    let next = filtered[next_pos];
    app.themes.selected_preset = next;
    ensure_theme_visible(app);
    stage_theme_preview(app, next);
}

pub(crate) fn ensure_theme_visible(app: &mut WorkbenchApp) {
    let filtered = filtered_preset_indices(app);
    let total = filtered.len();
    let vis = app.themes.last_visible_rows.max(1);
    if total == 0 {
        app.themes.scroll_offset = 0;
        return;
    }
    let pos = filtered
        .iter()
        .position(|&idx| idx == app.themes.selected_preset)
        .unwrap_or(0);
    if pos < app.themes.scroll_offset {
        app.themes.scroll_offset = pos;
    } else if pos >= app.themes.scroll_offset + vis {
        app.themes.scroll_offset = pos + 1 - vis;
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
    app.themes_auto_ref_suppressed = false;
    stage_theme_preview(app, app.themes.selected_preset);
}

/// Handles keyboard input when `[2] Main Pane` is focused on `WorkbenchTab::Themes`.
pub fn handle_themes_key(app: &mut WorkbenchApp, code: KeyCode) {
    match code {
        KeyCode::Up | KeyCode::Char('k') => move_theme_selection(app, -1),
        KeyCode::Down | KeyCode::Char('j') => move_theme_selection(app, 1),
        KeyCode::Home | KeyCode::Char('g') => {
            if let Some(&first) = filtered_preset_indices(app).first() {
                app.themes.selected_preset = first;
                app.themes.scroll_offset = 0;
                stage_theme_preview(app, first);
            }
        }
        KeyCode::End | KeyCode::Char('G') => {
            if let Some(&last) = filtered_preset_indices(app).last() {
                app.themes.selected_preset = last;
                ensure_theme_visible(app);
                stage_theme_preview(app, last);
            }
        }
        KeyCode::Left | KeyCode::Char('h') => cycle_theme_apply_mode(app, -1),
        KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('s') => cycle_theme_apply_mode(app, 1),
        KeyCode::Char('f') => cycle_theme_filter(app, 1),
        KeyCode::Char('F') => cycle_theme_filter(app, -1),
        KeyCode::Char('b') => {
            toggle_theme_bg(app);
        }
        KeyCode::Enter | KeyCode::Char('a') => {
            apply_selected_theme(app);
        }
        KeyCode::Char('r') => revert_theme_preview(app),
        KeyCode::Char('R') => {
            reload_themes_catalog(app);
            stage_theme_preview(app, app.themes.selected_preset);
        }
        KeyCode::Char('y') => open_theme_export_dialog(app),
        KeyCode::Char('p') => open_theme_import_dialog(app),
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
    for &(filter, rect) in &app.themes.filter_rects {
        if rect_contains(rect, col, row) {
            set_theme_filter(app, filter);
            return true;
        }
    }
    for &(mode, rect) in &app.themes.scope_rects {
        if rect_contains(rect, col, row) {
            if app.themes.apply_mode != mode {
                app.themes.apply_mode = mode;
                app.themes_auto_ref_suppressed = false;
            }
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
    if rect_contains(app.themes.export_button_rect, col, row) {
        open_theme_export_dialog(app);
        return true;
    }
    if rect_contains(app.themes.import_button_rect, col, row) {
        open_theme_import_dialog(app);
        return true;
    }
    if rect_contains(app.themes.bg_toggle_rect, col, row) {
        toggle_theme_bg(app);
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
    app.themes.filter_rects.clear();
    app.themes.preset_rects.clear();
    app.themes.scope_rects.clear();
    app.themes.apply_button_rect = Rect::default();
    app.themes.revert_button_rect = Rect::default();
    app.themes.reload_button_rect = Rect::default();
    app.themes.export_button_rect = Rect::default();
    app.themes.import_button_rect = Rect::default();
    app.themes.bg_toggle_rect = Rect::default();

    if area.width < 8 || area.height < 1 {
        return;
    }

    // Row 0: Kind filter tabs
    let filter_row = Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: 1,
    };
    render_filter_row(frame, app, filter_row);

    if area.height < 2 {
        return;
    }

    // Row 1: Scope selector
    let scope_row = Rect {
        x: area.x,
        y: area.y.saturating_add(1),
        width: area.width,
        height: 1,
    };
    render_scope_row(frame, app, scope_row);

    if area.height < 3 {
        return;
    }

    // Row 2: Action buttons + live Theme BG toggle pill
    let action_row = Rect {
        x: area.x,
        y: area.y.saturating_add(2),
        width: area.width,
        height: 1,
    };
    render_action_row(frame, app, action_row);

    let mut next_y = area.y.saturating_add(3);
    let mut remaining_h = area.height.saturating_sub(3);
    if remaining_h == 0 {
        return;
    }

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

    let filtered = filtered_preset_indices(app);
    let color_level = app.resolved_color_level();
    let use_theme_bg = app.effective_preview_config().globals.use_theme_bg;

    if filtered.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "No presets match the active kind filter.",
                Style::default().fg(Color::Gray),
            )),
            Rect {
                x: area.x,
                y: next_y,
                width: area.width,
                height: 1,
            },
        );
    } else {
        let presets = &app.themes.catalog.presets;
        let start = app.themes.scroll_offset;
        let end = (start + list_h).min(filtered.len());

        for (offset, &idx) in filtered[start..end].iter().enumerate() {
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
            let line = format_preset_row(
                preset,
                selected,
                icons,
                color_level,
                use_theme_bg,
                area.width,
            );
            if selected {
                frame.render_widget(
                    Paragraph::new(selected_row_line(line, row_rect.width, icons)),
                    row_rect,
                );
            } else {
                let style = if hovered {
                    Style::default().bg(Color::Black)
                } else {
                    Style::default()
                };
                frame.render_widget(Paragraph::new(line).style(style), row_rect);
            }
        }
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
        } else if let Some(preset) = app.themes.catalog.presets.get(app.themes.selected_preset) {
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

fn theme_kind_label(kind: ThemeKind) -> &'static str {
    match kind {
        ThemeKind::Layout => "Layout",
        ThemeKind::Color => "Color",
        ThemeKind::Compound => "Compound",
    }
}

fn theme_kind_color(kind: ThemeKind) -> Color {
    match kind {
        ThemeKind::Layout => Color::Blue,
        ThemeKind::Color => Color::Magenta,
        ThemeKind::Compound => Color::Green,
    }
}

fn palette_swatch_colors(preset: &Preset) -> Option<([Option<ColorSpec>; 5], Option<ColorSpec>)> {
    let palette = preset.visual_globals.palette.as_ref()?;
    let dots = [
        palette.fg.or(preset.visual_globals.fg),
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
    Some((dots, palette.bg.or(preset.visual_globals.bg)))
}

fn build_five_dot_swatch_spans(
    dots: [Option<ColorSpec>; 5],
    bg: Option<ColorSpec>,
    icons: TuiIcons,
    level: ResolvedColorLevel,
    use_theme_bg: bool,
    spaced: bool,
) -> Vec<Span<'static>> {
    let swatch_bg = if use_theme_bg {
        bg.and_then(|c| color_spec_to_ratatui(c, level))
    } else {
        None
    };
    let mut spans = Vec::with_capacity(if spaced { 10 } else { 6 });
    spans.push(Span::raw(" "));
    let pad_style = swatch_bg.map_or_else(Style::default, |b| Style::default().bg(b));
    if swatch_bg.is_some() {
        spans.push(Span::styled(" ", pad_style));
    }
    for (idx, color_opt) in dots.iter().enumerate() {
        if idx > 0 && spaced {
            spans.push(Span::styled(" ", pad_style));
        }
        let mut style = pad_style;
        if let Some(fg) = color_opt.and_then(|c| color_spec_to_ratatui(c, level)) {
            style = style.fg(fg);
        }
        spans.push(Span::styled(icons.swatch_dot.to_owned(), style));
    }
    if swatch_bg.is_some() {
        spans.push(Span::styled(" ", pad_style));
    }
    spans
}

fn format_preset_row(
    preset: &Preset,
    selected: bool,
    icons: TuiIcons,
    level: ResolvedColorLevel,
    use_theme_bg: bool,
    row_width: u16,
) -> Line<'static> {
    let prefix = icons.row_prefix(selected);
    let mut spans = vec![
        Span::styled(
            prefix.to_owned(),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{} ", theme_kind_label(preset.kind)),
            Style::default().fg(theme_kind_color(preset.kind)),
        ),
    ];
    if matches!(preset.source, PresetSource::User { .. }) {
        spans.push(Span::styled("User · ", Style::default().fg(Color::Yellow)));
    }
    spans.push(Span::styled(
        preset.name.clone(),
        Style::default().fg(Color::White).add_modifier(if selected {
            Modifier::BOLD
        } else {
            Modifier::empty()
        }),
    ));

    if let Some((dots, bg)) = palette_swatch_colors(preset) {
        let spaced = row_width >= 56;
        spans.extend(build_five_dot_swatch_spans(
            dots,
            bg,
            icons,
            level,
            use_theme_bg,
            spaced,
        ));
    }

    if row_width >= 72 {
        let tags = if preset.tags.is_empty() {
            String::new()
        } else {
            format!(" · {}", preset.tags.join(", "))
        };
        spans.push(Span::styled(
            format!(" ({}){tags}", preset.id),
            Style::default().fg(Color::Gray),
        ));
    }

    Line::from(spans)
}

fn render_filter_row(frame: &mut Frame<'_>, app: &mut WorkbenchApp, row: Rect) {
    let icons = app.icons();
    let counts: [usize; 4] = [
        count_for_filter(app, ThemeFilterKind::All),
        count_for_filter(app, ThemeFilterKind::Layout),
        count_for_filter(app, ThemeFilterKind::Color),
        count_for_filter(app, ThemeFilterKind::Compound),
    ];
    let full_labels: [String; 4] = [
        format!("{} ({})", ThemeFilterKind::All.label(), counts[0]),
        format!("{} ({})", ThemeFilterKind::Layout.label(), counts[1]),
        format!("{} ({})", ThemeFilterKind::Color.label(), counts[2]),
        format!("{} ({})", ThemeFilterKind::Compound.label(), counts[3]),
    ];
    let no_count_labels: [String; 4] = [
        ThemeFilterKind::All.label().to_owned(),
        ThemeFilterKind::Layout.label().to_owned(),
        ThemeFilterKind::Color.label().to_owned(),
        ThemeFilterKind::Compound.label().to_owned(),
    ];
    let short_labels: [String; 4] = [
        ThemeFilterKind::All.short_label().to_owned(),
        ThemeFilterKind::Layout.short_label().to_owned(),
        ThemeFilterKind::Color.short_label().to_owned(),
        ThemeFilterKind::Compound.short_label().to_owned(),
    ];

    let active_idx = ThemeFilterKind::ALL
        .iter()
        .position(|&k| k == app.themes.filter_kind)
        .unwrap_or(0);
    let pill_label = |base: &str, active: bool| -> String {
        if active {
            format!("{} {base}", icons.swatch_dot)
        } else {
            base.to_owned()
        }
    };
    let total_width = |labels: &[String; 4]| -> usize {
        labels
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let text = pill_label(l, i == active_idx);
                usize::from(soft_pill_width(&text, false, icons))
            })
            .sum::<usize>()
            + labels.len().saturating_sub(1)
    };
    let row_w = usize::from(row.width);
    let chosen: &[String; 4] = if total_width(&full_labels) <= row_w {
        &full_labels
    } else if total_width(&no_count_labels) <= row_w {
        &no_count_labels
    } else {
        &short_labels
    };

    let mut cursor = row.x;
    let right = row.right();
    for (idx, &kind) in ThemeFilterKind::ALL.iter().enumerate() {
        let active = kind == app.themes.filter_kind;
        let label = pill_label(&chosen[idx], active);
        let btn_w = soft_pill_width(&label, false, icons).min(right.saturating_sub(cursor));
        if btn_w == 0 {
            break;
        }
        let rect = Rect {
            x: cursor,
            y: row.y,
            width: btn_w,
            height: 1,
        };
        app.themes.filter_rects.push((kind, rect));
        let spans = if active {
            soft_pill_spans(&label, Color::Black, Color::Cyan, true, true, icons)
        } else {
            soft_pill_spans(&label, Color::Gray, Color::Reset, false, false, icons)
        };
        frame.render_widget(Paragraph::new(Line::from(spans)), rect);
        cursor = cursor.saturating_add(btn_w).saturating_add(1).min(right);
    }
}

fn render_scope_row(frame: &mut Frame<'_>, app: &mut WorkbenchApp, row: Rect) {
    let icons = app.icons();
    let mut cursor = row.x;
    let right = row.right();
    let label = "Scope: ";
    let label_w = u16::try_from(display_width_plain(label))
        .unwrap_or(7)
        .min(row.width);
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
        let btn_label = mode.label();
        let btn_w = soft_pill_width(btn_label, false, icons).min(right.saturating_sub(cursor));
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
        let spans = if active {
            soft_pill_spans(btn_label, Color::Black, Color::Cyan, true, true, icons)
        } else {
            soft_pill_spans(btn_label, Color::Gray, Color::Reset, false, false, icons)
        };
        frame.render_widget(Paragraph::new(Line::from(spans)), rect);
        cursor = cursor.saturating_add(btn_w).saturating_add(1).min(right);
    }
}

fn render_action_row(frame: &mut Frame<'_>, app: &mut WorkbenchApp, row: Rect) {
    let icons = app.icons();
    let use_theme_bg = app.effective_preview_config().globals.use_theme_bg;
    let full_switch_spans = semantic_switch_spans(use_theme_bg, "Solid", "Transparent", icons);
    let short_switch_spans = semantic_switch_spans(use_theme_bg, "On", "Off", icons);
    let bare_switch_spans = vec![Span::styled(
        icons.toggle_switch(use_theme_bg),
        if use_theme_bg {
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        },
    )];
    let spans_width = |spans: &[Span<'_>]| -> usize {
        spans
            .iter()
            .map(|s| display_width_plain(s.content.as_ref()))
            .sum()
    };
    let full_switch_w = spans_width(&full_switch_spans);
    let short_switch_w = spans_width(&short_switch_spans);
    let bare_switch_w = spans_width(&bare_switch_spans);
    let prefix_w = display_width_plain("BG: ");
    let bg_full_w = prefix_w + full_switch_w;

    let full_buttons: [(&str, Color, usize); 5] = [
        ("\u{2713} Apply (Enter)", Color::Green, 0),
        ("Revert (r)", Color::Yellow, 1),
        ("Reload (R)", Color::Cyan, 2),
        ("Export (y)", Color::Magenta, 3),
        ("Import (p)", Color::Blue, 4),
    ];
    let med_buttons: [(&str, Color, usize); 5] = [
        ("\u{2713} Apply", Color::Green, 0),
        ("Revert", Color::Yellow, 1),
        ("Reload", Color::Cyan, 2),
        ("Export", Color::Magenta, 3),
        ("Import", Color::Blue, 4),
    ];
    let compact_buttons: [(&str, Color, usize); 5] = [
        ("Apply", Color::Green, 0),
        ("Rev", Color::Yellow, 1),
        ("Rel", Color::Cyan, 2),
        ("Exp", Color::Magenta, 3),
        ("Imp", Color::Blue, 4),
    ];
    let ultra_buttons: [(&str, Color, usize); 5] = [
        ("\u{2713}", Color::Green, 0),
        ("r", Color::Yellow, 1),
        ("R", Color::Cyan, 2),
        ("y", Color::Magenta, 3),
        ("p", Color::Blue, 4),
    ];

    let buttons_width = |btns: &[(&str, Color, usize); 5]| -> usize {
        btns.iter()
            .map(|(l, _, _)| display_width_plain(l) + 4)
            .sum::<usize>()
            + btns.len().saturating_sub(1)
    };

    #[derive(Clone, Copy)]
    enum BgDisplay {
        FullWithPrefix,
        Full,
        Short,
        Bare,
    }

    let row_w = usize::from(row.width);
    let (buttons, bg_mode): (&[(&str, Color, usize); 5], BgDisplay) =
        if buttons_width(&full_buttons) + 1 + bg_full_w <= row_w {
            (&full_buttons, BgDisplay::FullWithPrefix)
        } else if buttons_width(&med_buttons) + 1 + bg_full_w <= row_w {
            (&med_buttons, BgDisplay::FullWithPrefix)
        } else if buttons_width(&med_buttons) + 1 + full_switch_w <= row_w {
            (&med_buttons, BgDisplay::Full)
        } else if buttons_width(&compact_buttons) + 1 + full_switch_w <= row_w {
            (&compact_buttons, BgDisplay::Full)
        } else if buttons_width(&compact_buttons) + 1 + short_switch_w <= row_w {
            (&compact_buttons, BgDisplay::Short)
        } else if buttons_width(&compact_buttons) + 1 + bare_switch_w <= row_w {
            (&compact_buttons, BgDisplay::Bare)
        } else if buttons_width(&ultra_buttons) + 1 + short_switch_w <= row_w {
            (&ultra_buttons, BgDisplay::Short)
        } else {
            (&ultra_buttons, BgDisplay::Bare)
        };

    let mut cursor = row.x;
    let right = row.right();
    for &(label, color, kind) in buttons {
        let span = action_pill_span(label, color, true);
        let w = u16::try_from(display_width_plain(span.content.as_ref()))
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
            2 => app.themes.reload_button_rect = rect,
            3 => app.themes.export_button_rect = rect,
            _ => app.themes.import_button_rect = rect,
        }
        frame.render_widget(Paragraph::new(span), rect);
        cursor = cursor.saturating_add(w).saturating_add(1).min(right);
    }

    let bg_avail = right.saturating_sub(cursor);
    if bg_avail > 0 {
        let bg_spans = match bg_mode {
            BgDisplay::FullWithPrefix => {
                let mut out = Vec::with_capacity(full_switch_spans.len() + 1);
                out.push(Span::styled("BG: ", Style::default().fg(Color::DarkGray)));
                out.extend(full_switch_spans);
                out
            }
            BgDisplay::Full => full_switch_spans,
            BgDisplay::Short => short_switch_spans,
            BgDisplay::Bare => bare_switch_spans,
        };
        let total_bg_w = spans_width(&bg_spans);
        let bg_w = u16::try_from(total_bg_w).unwrap_or(0).min(bg_avail);
        let bg_x = right.saturating_sub(bg_w).max(cursor);
        let bg_rect = Rect {
            x: bg_x,
            y: row.y,
            width: bg_w,
            height: 1,
        };
        app.themes.bg_toggle_rect = bg_rect;
        frame.render_widget(Paragraph::new(Line::from(bg_spans)), bg_rect);
    }
}

fn push_labeled_palette_swatch(
    spans: &mut Vec<Span<'static>>,
    label: &str,
    color: Option<ColorSpec>,
    swatch_bg: Option<Color>,
    icons: TuiIcons,
    level: ResolvedColorLevel,
) {
    if !spans.is_empty() {
        spans.push(Span::raw("  "));
    }
    spans.push(Span::styled(
        format!("{label}: "),
        Style::default().fg(Color::Gray),
    ));
    let mut dot_style = Style::default();
    if let Some(bg) = swatch_bg {
        dot_style = dot_style.bg(bg);
    }
    if let Some(fg) = color.and_then(|c| color_spec_to_ratatui(c, level)) {
        dot_style = dot_style.fg(fg);
    }
    spans.push(Span::styled(icons.swatch_dot.to_owned(), dot_style));
}

fn append_palette_details(
    lines: &mut Vec<Line<'static>>,
    palette: &ThemePalette,
    icons: TuiIcons,
    level: ResolvedColorLevel,
    use_theme_bg: bool,
    width: usize,
) {
    lines.push(Line::from(String::new()));
    lines.push(section_divider_line("Palette Swatches", width));
    let swatch_bg = if use_theme_bg {
        palette.bg.and_then(|c| color_spec_to_ratatui(c, level))
    } else {
        None
    };

    let mut row1 = Vec::new();
    push_labeled_palette_swatch(&mut row1, "FG", palette.fg, swatch_bg, icons, level);
    push_labeled_palette_swatch(&mut row1, "BG", palette.bg, None, icons, level);
    push_labeled_palette_swatch(&mut row1, "Info", palette.info, swatch_bg, icons, level);
    lines.push(Line::from(row1));

    let mut row2 = Vec::new();
    push_labeled_palette_swatch(&mut row2, "Ok", palette.success, swatch_bg, icons, level);
    push_labeled_palette_swatch(&mut row2, "Warn", palette.warning, swatch_bg, icons, level);
    push_labeled_palette_swatch(&mut row2, "Crit", palette.critical, swatch_bg, icons, level);
    lines.push(Line::from(row2));

    if palette.surface.is_some() || palette.surface_alt.is_some() {
        let mut row3 = Vec::new();
        if palette.surface.is_some() {
            push_labeled_palette_swatch(
                &mut row3,
                "Surface",
                palette.surface,
                None,
                icons,
                level,
            );
        }
        if palette.surface_alt.is_some() {
            let alt_label = if width >= 26 { "Surface Alt" } else { "Alt" };
            push_labeled_palette_swatch(
                &mut row3,
                alt_label,
                palette.surface_alt,
                None,
                icons,
                level,
            );
        }
        lines.push(Line::from(row3));
    }
}

/// Renders detailed metadata and `PresetDiagnostic` warnings in the `[3]` side pane when split.
pub fn render_themes_details(frame: &mut Frame<'_>, app: &WorkbenchApp, area: Rect) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let icons = app.icons();
    let level = app.resolved_color_level();
    let use_theme_bg = app.effective_preview_config().globals.use_theme_bg;
    let width = usize::from(area.width);
    let mut lines = Vec::new();
    if let Some(preset) = app.themes.catalog.presets.get(app.themes.selected_preset) {
        lines.push(Line::from(Span::styled(
            format!("Preset: {} ({})", preset.name, preset.id),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(format!(
            "Kind: {}",
            theme_kind_label(preset.kind)
        )));
        let src_str = match &preset.source {
            PresetSource::BuiltIn => "Built-in".to_owned(),
            PresetSource::User { path } => format!("User ({})", path.display()),
        };
        lines.push(Line::from(format!("Source: {src_str}")));
        if !preset.tags.is_empty() {
            lines.push(Line::from(format!("Tags: {}", preset.tags.join(", "))));
        }
        lines.push(Line::from(format!("Lines: {}", preset.lines.len())));
        lines.push(Line::from(format!(
            "Paired Title: {}",
            if preset.title.is_some() { "Yes" } else { "No" }
        )));
        lines.push(Line::from(format!(
            "Scope: {}",
            app.themes.apply_mode.label()
        )));
        let mut bg_line = vec![Span::raw("Theme BG: ")];
        bg_line.extend(semantic_switch_spans(
            use_theme_bg,
            "Solid",
            "Transparent",
            icons,
        ));
        lines.push(Line::from(bg_line));
        if let Some(ref palette) = preset.visual_globals.palette {
            append_palette_details(&mut lines, palette, icons, level, use_theme_bg, width);
        }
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
        lines.push(section_divider_line("Preset Diagnostics", width));
        for diag in &app.themes.catalog.diagnostics {
            lines.push(Line::from(Span::styled(
                format!("{} {diag}", icons.status_warn),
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

    #[test]
    fn rounded_pills_switches_and_dividers_render_with_aligned_hit_rects() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let dir = temp_dir("rounded-ui");
        let mut app = test_app_with_dir(&dir);
        app.set_tab(WorkbenchTab::Themes);
        // Select a color preset so Theme Details includes Palette Swatches divider.
        if let Some(idx) = app
            .themes
            .catalog
            .presets
            .iter()
            .position(|p| p.visual_globals.palette.is_some())
        {
            app.themes.selected_preset = idx;
        }

        let area = Rect::new(0, 0, 80, 18);
        let backend = TestBackend::new(area.width, area.height);
        let mut terminal = Terminal::new(backend).expect("create test terminal");
        terminal
            .draw(|frame| {
                render_themes_pane(frame, &mut app, area);
            })
            .expect("draw themes pane");
        let buf = terminal.backend().buffer();
        let pane_text: String = (0..area.height)
            .map(|y| {
                (0..area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        // Filter row active pill uses swatch dot without square brackets.
        assert!(pane_text.contains("● All"));
        assert!(!pane_text.contains("[All"));
        assert!(!pane_text.contains("[Lines Only]"));
        assert!(pane_text.contains("( ✓ Apply"));
        assert!(pane_text.contains("( Revert"));
        assert!(pane_text.contains("( Reload"));
        assert!(pane_text.contains("(○─) Transparent"));

        // Exact hit rect widths match rendered soft pills.
        let filter_row_text = |rect: Rect| -> String {
            (rect.x..rect.right())
                .map(|x| buf[(x, rect.y)].symbol())
                .collect()
        };
        for &(kind, rect) in &app.themes.filter_rects {
            let text = filter_row_text(rect);
            assert!(
                text.starts_with(' ') && text.ends_with(' '),
                "filter pill {kind:?}: {text:?}"
            );
            assert!(!text.contains('[') && !text.contains(']'));
        }
        for &(mode, rect) in &app.themes.scope_rects {
            let text = filter_row_text(rect);
            assert!(
                text.starts_with(' ') && text.ends_with(' '),
                "scope pill {mode:?}: {text:?}"
            );
            assert!(!text.contains('[') && !text.contains(']'));
        }
        assert!(filter_row_text(app.themes.apply_button_rect).starts_with("( "));
        assert!(filter_row_text(app.themes.apply_button_rect).ends_with(" )"));
        assert!(filter_row_text(app.themes.revert_button_rect).starts_with("( "));
        assert!(filter_row_text(app.themes.reload_button_rect).starts_with("( "));
        let bg_rect = app.themes.bg_toggle_rect;
        assert!(filter_row_text(bg_rect).contains("(○─) Transparent"));

        // Clicking bg_toggle_rect toggles Theme BG to Solid switch.
        assert!(handle_themes_click(&mut app, bg_rect.x, bg_rect.y));
        assert!(app.config.globals.use_theme_bg);
        terminal
            .draw(|frame| {
                render_themes_pane(frame, &mut app, area);
            })
            .expect("redraw themes pane");
        let buf2 = terminal.backend().buffer();
        let bg_text_on: String = (app.themes.bg_toggle_rect.x..app.themes.bg_toggle_rect.right())
            .map(|x| buf2[(x, app.themes.bg_toggle_rect.y)].symbol())
            .collect();
        assert!(bg_text_on.contains("(─●) Solid"));

        // Theme Details renders section divider lines and semantic switch.
        let det_area = Rect::new(0, 0, 48, 20);
        let det_backend = TestBackend::new(det_area.width, det_area.height);
        let mut det_term = Terminal::new(det_backend).expect("create details terminal");
        det_term
            .draw(|frame| {
                render_themes_details(frame, &app, det_area);
            })
            .expect("draw themes details");
        let det_buf = det_term.backend().buffer();
        let det_text: String = (0..det_area.height)
            .map(|y| {
                (0..det_area.width)
                    .map(|x| det_buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(det_text.contains("── Palette Swatches ──"));
        assert!(det_text.contains("Theme BG: (─●) Solid"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn themes_nerd_font_caps_active_filters_scope_and_right_caps_selected_row() {
        use crate::config::NerdFontMode;
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let dir = temp_dir("nf-caps-rows");
        let mut app = test_app_with_dir(&dir);
        app.config.globals.nerd_font = NerdFontMode::On;
        app.config.globals.use_theme_bg = true;
        app.set_tab(WorkbenchTab::Themes);
        // Select a color preset with a palette so the 5-dot swatch background is present.
        let kw_idx = app
            .themes
            .catalog
            .presets
            .iter()
            .position(|p| p.id == "kanagawa-wave")
            .expect("kanagawa-wave preset");
        app.themes.selected_preset = kw_idx;
        let expected_swatch_bg = color_spec_to_ratatui(
            app.themes.catalog.presets[kw_idx]
                .visual_globals
                .palette
                .as_ref()
                .unwrap()
                .bg
                .unwrap(),
            app.resolved_color_level(),
        )
        .unwrap();

        let area = Rect::new(0, 0, 80, 18);
        let mut term = Terminal::new(TestBackend::new(area.width, area.height)).expect("term");
        term.draw(|f| render_themes_pane(f, &mut app, area))
            .expect("draw themes nf");
        let buf = term.backend().buffer();

        // Active kind tab (`All`) and active scope pill (`Lines Only`) get tight rounded caps.
        let (_, all_r) = app.themes.filter_rects[0];
        assert_eq!(buf[(all_r.x, all_r.y)].symbol(), "\u{e0b6}");
        assert_eq!(buf[(all_r.right() - 1, all_r.y)].symbol(), "\u{e0b4}");
        let (_, layout_r) = app.themes.filter_rects[1];
        assert_eq!(buf[(layout_r.x, layout_r.y)].symbol(), " ");

        let (_, scope0_r) = app.themes.scope_rects[0];
        assert_eq!(buf[(scope0_r.x, scope0_r.y)].symbol(), "\u{e0b6}");
        assert_eq!(buf[(scope0_r.right() - 1, scope0_r.y)].symbol(), "\u{e0b4}");
        let (_, scope1_r) = app.themes.scope_rects[1];
        assert_eq!(buf[(scope1_r.x, scope1_r.y)].symbol(), " ");

        // Selected row uses right-capped `selected_row_line` preserving explicit 5-dot swatch bg.
        let kw_rect = app
            .themes
            .preset_rects
            .iter()
            .find(|(idx, _)| *idx == kw_idx)
            .expect("kw rect")
            .1;
        let cap_cell = &buf[(kw_rect.right() - 1, kw_rect.y)];
        assert_eq!(cap_cell.symbol(), "\u{e0b4}");
        assert_eq!(cap_cell.fg, Color::DarkGray);
        assert_eq!(cap_cell.bg, Color::Reset);
        let swatch_bg_preserved = (kw_rect.x..kw_rect.right() - 1)
            .any(|x| buf[(x, kw_rect.y)].symbol() == "\u{25cf}" && buf[(x, kw_rect.y)].bg == expected_swatch_bg);
        assert!(swatch_bg_preserved, "expected 5-dot swatch bg preserved on selected row");

        // Nerd Font OFF omits BMP PUA cap glyphs cleanly.
        app.config.globals.nerd_font = NerdFontMode::Off;
        stage_theme_preview(&mut app, kw_idx);
        let mut term_off = Terminal::new(TestBackend::new(area.width, area.height)).expect("term");
        term_off
            .draw(|f| render_themes_pane(f, &mut app, area))
            .expect("draw themes off");
        let off_text: String = (0..area.height)
            .map(|y| {
                (0..area.width)
                    .map(|x| term_off.backend().buffer()[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<String>();
        assert!(!off_text.contains('\u{e0b6}'));
        assert!(!off_text.contains('\u{e0b4}'));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn themes_details_renders_surface_and_surface_alt_swatches_with_nf_off_parity() {
        use crate::config::NerdFontMode;
        use crate::tui::symbol_picker::contains_bmp_pua;
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let dir = temp_dir("surface-swatches");
        let mut app = test_app_with_dir(&dir);
        app.set_tab(WorkbenchTab::Themes);

        for preset_id in ["kanagawa-wave", "catppuccin-pilled", "kanagawa-powerline"] {
            let idx = app
                .themes
                .catalog
                .presets
                .iter()
                .position(|p| p.id == preset_id)
                .unwrap_or_else(|| panic!("expected built-in preset {preset_id}"));
            app.themes.selected_preset = idx;
            let pal = app.themes.catalog.presets[idx]
                .visual_globals
                .palette
                .as_ref()
                .expect("preset palette");
            let expected_surface =
                color_spec_to_ratatui(pal.surface.expect("palette.surface"), app.resolved_color_level())
                    .expect("surface color");
            let expected_surface_alt = color_spec_to_ratatui(
                pal.surface_alt.expect("palette.surface_alt"),
                app.resolved_color_level(),
            )
            .expect("surface_alt color");

            for nf_mode in [NerdFontMode::On, NerdFontMode::Off] {
                app.config.globals.nerd_font = nf_mode;
                let area = Rect::new(0, 0, 48, 22);
                let mut term =
                    Terminal::new(TestBackend::new(area.width, area.height)).expect("term");
                term.draw(|f| render_themes_details(f, &app, area))
                    .expect("draw details");
                let buf = term.backend().buffer();
                let text: String = (0..area.height)
                    .map(|y| {
                        (0..area.width)
                            .map(|x| buf[(x, y)].symbol())
                            .collect::<String>()
                    })
                    .collect::<Vec<_>>()
                    .join("\n");

                assert!(
                    text.contains("Surface: \u{25cf}"),
                    "{preset_id} ({nf_mode:?}) missing Surface swatch:\n{text}"
                );
                assert!(
                    text.contains("Surface Alt: \u{25cf}"),
                    "{preset_id} ({nf_mode:?}) missing Surface Alt swatch:\n{text}"
                );
                if nf_mode == NerdFontMode::Off {
                    assert!(
                        !contains_bmp_pua(&text),
                        "BMP PUA leaked in Themes details under NerdFontMode::Off"
                    );
                }

                // Verify swatch dots actually carry the palette surface and surface_alt colors.
                let has_surface_dot = (0..area.height).any(|y| {
                    (0..area.width)
                        .any(|x| buf[(x, y)].symbol() == "\u{25cf}" && buf[(x, y)].fg == expected_surface)
                });
                let has_surface_alt_dot = (0..area.height).any(|y| {
                    (0..area.width).any(|x| {
                        buf[(x, y)].symbol() == "\u{25cf}" && buf[(x, y)].fg == expected_surface_alt
                    })
                });
                assert!(has_surface_dot, "{preset_id}: missing colored surface dot");
                assert!(
                    has_surface_alt_dot,
                    "{preset_id}: missing colored surface_alt dot"
                );
            }
        }

        // Narrow detail pane (< 26 cols) compacts "Surface Alt" to "Alt" cleanly without PUA.
        app.config.globals.nerd_font = NerdFontMode::Off;
        let narrow_area = Rect::new(0, 0, 22, 22);
        let mut narrow_term =
            Terminal::new(TestBackend::new(narrow_area.width, narrow_area.height)).expect("term");
        narrow_term
            .draw(|f| render_themes_details(f, &app, narrow_area))
            .expect("draw narrow details");
        let narrow_buf = narrow_term.backend().buffer();
        let narrow_text: String = (0..narrow_area.height)
            .map(|y| {
                (0..narrow_area.width)
                    .map(|x| narrow_buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(narrow_text.contains("Surface: \u{25cf}"));
        assert!(narrow_text.contains("Alt: \u{25cf}"));
        assert!(!contains_bmp_pua(&narrow_text));

        let _ = fs::remove_dir_all(&dir);
    }
}
