//! Live preview workbench chrome rendering (title bar, mode/mock strip, F8 banner,
//! middle workspace gallery/inspector, bottom status line preview, footer, and resize guard).

use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

use crate::config::{Config, ConfigStatus, GlobalConfig, LineConfig, PaddingSpec, widget_ids};
use crate::render::{
    DEFAULT_TITLE_SEPARATOR, display_width_plain, sanitize_title_separator, sanitize_title_text,
};
use crate::tui::app::{
    LineAction, PreviewDockMode, WorkbenchApp, WorkbenchSection, WorkbenchTab,
};
use crate::tui::color_picker::render_color_picker_modal;
use crate::tui::shape_picker::render_shape_picker_modal;
use crate::tui::symbol_picker::render_symbol_picker_modal;
use crate::tui::dialogs::render_active_dialog;
use crate::tui::gallery::render_gallery;
use crate::tui::host_tab::{render_host_details, render_host_pane};
use crate::tui::icons::TuiIcons;
use crate::tui::inspector::render_inspector;
use crate::tui::interaction::{CellFeedback, TitleHitSpan};
use crate::tui::layout::{
    LayoutMode, MIN_VIEWPORT_HEIGHT, MIN_VIEWPORT_WIDTH, WorkbenchLayout, edit_mode_toggle_label,
    line_action_label, ref_toggle_label,
};
use crate::tui::render_bridge::rendered_status_line_to_ratatui_lines;
use crate::tui::settings::render_settings_window;
use crate::tui::style::{rounded_block, rounded_block_plain, soft_pill_spans, soft_pill_width};
use crate::tui::themes::{render_themes_details, render_themes_pane};
use crate::tui::welcome::render_welcome_window;
use crate::widgets::WidgetOutput;

/// Renders the entire workbench frame for `app` using pre-computed `layout`.
pub fn render_chrome(frame: &mut Frame<'_>, app: &mut WorkbenchApp, layout: &WorkbenchLayout) {
    if layout.mode == LayoutMode::TooSmall {
        render_too_small_guard(frame, layout.area);
        return;
    }

    render_top_strip(frame, app, layout);
    if let Some(banner_rect) = layout.degraded_banner {
        render_degraded_banner(frame, app, banner_rect);
    }
    render_middle_workspace(frame, app, layout);
    render_bottom_preview(frame, app, layout);
    render_footer(frame, app, layout.footer);
    if app.settings.open {
        render_settings_window(frame, app, layout.middle_area);
    }
    if app.welcome.open {
        render_welcome_window(frame, app, layout.middle_area);
    }
    if app.color_picker.open {
        render_color_picker_modal(frame, app, layout.area, layout.middle_area);
    }
    if app.symbol_picker.open {
        render_symbol_picker_modal(frame, app, layout.area, layout.middle_area);
    }
    if app.shape_picker.open {
        render_shape_picker_modal(frame, app, layout.area, layout.middle_area);
    }
    if app.dialogs.is_open() {
        render_active_dialog(frame, app, layout.area);
    }
}

/// Renders a clean minimum-viewport resize prompt when the terminal is below `40x12`.
pub fn render_too_small_guard(frame: &mut Frame<'_>, area: Rect) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let msg = format!(
        "Terminal too small ({}x{}).\nMinimum required: {}x{}.\nPlease resize terminal.",
        area.width, area.height, MIN_VIEWPORT_WIDTH, MIN_VIEWPORT_HEIGHT
    );
    let top_pad = area.height.saturating_sub(3) / 2;
    let target = Rect {
        x: area.x,
        y: area.y.saturating_add(top_pad),
        width: area.width,
        height: area.height.saturating_sub(top_pad),
    };
    let paragraph = Paragraph::new(msg)
        .alignment(Alignment::Center)
        .style(Style::default().fg(Color::Yellow));
    frame.render_widget(paragraph, target);
}

/// Renders the top single-line Window Title preview (`--title` output for active `MockScenario`)
/// and populates `app.title_bar_spans` for click/hover interaction.
pub fn render_title_bar(frame: &mut Frame<'_>, app: &mut WorkbenchApp, area: Rect) {
    app.title_bar_spans.clear();
    let label = Span::styled(
        "Title: ",
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    );
    if app.last_rendered_title.text.is_empty() {
        let line = Line::from(vec![
            label,
            Span::styled("(empty)", Style::default().fg(Color::DarkGray)),
        ]);
        let bar = Paragraph::new(line).style(Style::default().bg(Color::Black));
        frame.render_widget(bar, area);
        return;
    }

    let ctx = app.mock_scenario.build_context();
    let hover_feedback = app.prefs().hover_feedback;
    let preview_cfg = app.effective_preview_config().clone();
    let raw_sep = preview_cfg
        .title
        .separator
        .as_deref()
        .unwrap_or(DEFAULT_TITLE_SEPARATOR);
    let sep = sanitize_title_separator(raw_sep);
    let sep_w = u16::try_from(display_width_plain(&sep)).unwrap_or(0);

    let mut spans = vec![label];
    let mut cursor_x = area.x.saturating_add(7);
    let max_x = if let Some(max_len) = preview_cfg.title.max_length {
        area.x
            .saturating_add(7)
            .saturating_add(u16::try_from(max_len).unwrap_or(u16::MAX))
            .min(area.right())
    } else {
        area.right()
    };

    let mut part_idx = 0usize;
    let mut prev_hidden = false;
    for (widget_index, instance) in preview_cfg.title.widgets.iter().enumerate() {
        let eval = crate::widgets::RenderEvalOptions {
            merge_target_hidden: prev_hidden,
            home_dir: app.render_options.home_dir.clone(),
            nerd_font: false,
        };
        let out = app
            .registry
            .render_widget(&ctx, instance, &preview_cfg.globals, eval);
        match out {
            WidgetOutput::Hidden => {
                if instance.widget_type != widget_ids::SEPARATOR
                    && instance.widget_type != widget_ids::FLEX_SPACER
                {
                    prev_hidden = true;
                }
            }
            WidgetOutput::FlexSpacer => {}
            WidgetOutput::Visible(segment) => {
                if segment.is_separator {
                    continue;
                }
                let raw: String = segment.spans.iter().map(|s| s.text.as_str()).collect();
                let cleaned = sanitize_title_text(&raw);
                if cleaned.is_empty() {
                    prev_hidden = true;
                    continue;
                }
                prev_hidden = false;
                if part_idx > 0 && sep_w > 0 && cursor_x < max_x {
                    cursor_x = cursor_x.saturating_add(sep_w).min(max_x);
                }
                part_idx += 1;
                let w = u16::try_from(display_width_plain(&cleaned)).unwrap_or(0);
                let end_x = cursor_x.saturating_add(w).min(max_x);
                if end_x > cursor_x {
                    app.title_bar_spans.push(TitleHitSpan {
                        widget_index,
                        widget_type: instance.widget_type.clone(),
                        start_col: cursor_x,
                        end_col: end_x,
                        row: area.y,
                        hidden: false,
                    });
                }
                cursor_x = end_x;
            }
        }
    }

    // Preserve exact `last_rendered_title.text` characters, adding style feedback on active/hovered spans.
    let full = &app.last_rendered_title.text;
    let base_x = area.x.saturating_add(7);
    let mut byte_cursor = 0usize;
    let mut col_cursor = base_x;
    for span_meta in &app.title_bar_spans {
        let target_start = span_meta.start_col;
        let target_end = span_meta.end_col;
        if col_cursor < target_start {
            let gap_w = usize::from(target_start - col_cursor);
            let gap_str = take_cols(&full[byte_cursor..], gap_w);
            byte_cursor += gap_str.len();
            col_cursor = target_start;
            spans.push(Span::styled(gap_str, Style::default().fg(Color::White)));
        }
        let seg_w = usize::from(target_end.saturating_sub(col_cursor));
        let seg_str = take_cols(&full[byte_cursor..], seg_w);
        byte_cursor += seg_str.len();
        col_cursor = target_end;

        let style = match app
            .interaction
            .feedback_for_title_widget(span_meta.widget_index, hover_feedback)
        {
            Some(CellFeedback::Active) => Style::default()
                .fg(Color::Black)
                .bg(Color::Green)
                .add_modifier(Modifier::BOLD),
            Some(CellFeedback::Swap) => Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
            Some(CellFeedback::Place) => Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
            None => Style::default().fg(Color::White),
        };
        spans.push(Span::styled(seg_str, style));
    }
    if byte_cursor < full.len() {
        spans.push(Span::styled(
            full[byte_cursor..].to_owned(),
            Style::default().fg(Color::White),
        ));
    }

    let line = Line::from(spans);
    let bar = Paragraph::new(line).style(Style::default().bg(Color::Black));
    frame.render_widget(bar, area);
}

fn take_cols(s: &str, max_cols: usize) -> String {
    let mut out = String::new();
    let mut used = 0usize;
    for ch in s.chars() {
        let mut buf = [0u8; 4];
        let w = display_width_plain(ch.encode_utf8(&mut buf));
        if used + w > max_cols {
            break;
        }
        out.push(ch);
        used += w;
    }
    out
}

/// Renders the single-row `1` top navigation bar (soft pill `1`, tabs, dirty `•`, and `Settings`).
pub fn render_top_strip(frame: &mut Frame<'_>, app: &WorkbenchApp, layout: &WorkbenchLayout) {
    let icons = TuiIcons::for_nerd_font(layout.show_tab_icons);
    let badge_icons = app.icons();
    let top_focused = app.focused_section == WorkbenchSection::TopStrip;

    let prefix_w = layout.top_strip.width.min(3);
    if prefix_w > 0 {
        let (fg, bg) = if top_focused {
            (Color::Black, Color::Cyan)
        } else {
            (Color::Cyan, Color::DarkGray)
        };
        let pill_line = if prefix_w >= 3 {
            Line::from(soft_pill_spans("1", fg, bg, true, true, badge_icons))
        } else {
            Line::from(Span::styled(
                take_cols(" 1 ", usize::from(prefix_w)),
                Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
            ))
        };
        frame.render_widget(
            Paragraph::new(pill_line),
            Rect {
                x: layout.top_strip.x,
                y: layout.top_strip.y,
                width: prefix_w,
                height: 1,
            },
        );
    }

    for &(tab, rect) in &layout.tab_rects {
        if rect.width == 0 {
            continue;
        }
        let active = tab == app.active_tab;
        let tab_label = format!("{}{}", icons.tab_prefix(tab), tab.label());
        let full_w = soft_pill_width(&tab_label, true, badge_icons);
        let line = if rect.width >= full_w {
            if active {
                Line::from(soft_pill_spans(
                    &tab_label,
                    Color::Black,
                    Color::Green,
                    true,
                    true,
                    badge_icons,
                ))
            } else {
                Line::from(Span::styled(
                    format!(" {tab_label} "),
                    Style::default().fg(Color::Gray),
                ))
            }
        } else {
            let style = if active {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray)
            };
            Line::from(Span::styled(
                take_cols(&format!(" {tab_label} "), usize::from(rect.width)),
                style,
            ))
        };
        frame.render_widget(Paragraph::new(line), rect);
    }

    let tabs_end_x = layout
        .tab_rects
        .iter()
        .filter(|(_, r)| r.width > 0)
        .map(|(_, r)| r.right())
        .max()
        .unwrap_or_else(|| layout.top_strip.x.saturating_add(4));
    let right_limit = if layout.settings_button_rect.width > 0 {
        layout.settings_button_rect.x
    } else {
        layout.top_strip.right()
    };

    let mut cursor_x = tabs_end_x;
    if app.is_dirty() {
        let avail = right_limit.saturating_sub(cursor_x);
        if avail >= 2 {
            frame.render_widget(
                Paragraph::new(Span::styled(
                    " \u{2022}",
                    Style::default()
                        .fg(Color::LightRed)
                        .add_modifier(Modifier::BOLD),
                )),
                Rect {
                    x: cursor_x,
                    y: layout.top_strip.y,
                    width: 2,
                    height: 1,
                },
            );
            cursor_x = cursor_x.saturating_add(2);
        } else if avail == 1 {
            frame.render_widget(
                Paragraph::new(Span::styled(
                    "\u{2022}",
                    Style::default()
                        .fg(Color::LightRed)
                        .add_modifier(Modifier::BOLD),
                )),
                Rect {
                    x: cursor_x,
                    y: layout.top_strip.y,
                    width: 1,
                    height: 1,
                },
            );
            cursor_x = cursor_x.saturating_add(1);
        }
    }

    // Fallback: if bottom_header lacks room for the active preview/interaction badge, render it
    // cleanly before Settings whenever top_strip has spare columns.
    if let Some((badge_label, fg, bg)) = active_header_badge_spec(app)
        && !bottom_header_fits_badge(layout, &badge_label, badge_icons)
    {
        let gap = right_limit.saturating_sub(cursor_x);
        if gap >= 4 {
            let start_x = cursor_x.saturating_add(1);
            let max_w = right_limit.saturating_sub(start_x);
            let capped_w = soft_pill_width(&badge_label, true, badge_icons);
            let plain_w = soft_pill_width(&badge_label, false, badge_icons);
            if max_w >= capped_w && capped_w > 0 {
                frame.render_widget(
                    Paragraph::new(Line::from(soft_pill_spans(
                        &badge_label,
                        fg,
                        bg,
                        true,
                        true,
                        badge_icons,
                    ))),
                    Rect {
                        x: start_x,
                        y: layout.top_strip.y,
                        width: capped_w,
                        height: 1,
                    },
                );
            } else if max_w >= plain_w && plain_w > 0 {
                frame.render_widget(
                    Paragraph::new(Line::from(soft_pill_spans(
                        &badge_label,
                        fg,
                        bg,
                        true,
                        false,
                        badge_icons,
                    ))),
                    Rect {
                        x: start_x,
                        y: layout.top_strip.y,
                        width: plain_w,
                        height: 1,
                    },
                );
            } else {
                let text = take_cols(&format!(" {badge_label} "), usize::from(max_w));
                let w = u16::try_from(display_width_plain(&text)).unwrap_or(0);
                if w > 0 {
                    frame.render_widget(
                        Paragraph::new(Span::styled(
                            text,
                            Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
                        )),
                        Rect {
                            x: start_x,
                            y: layout.top_strip.y,
                            width: w,
                            height: 1,
                        },
                    );
                }
            }
        }
    }

    if layout.settings_button_rect.width > 0 {
        let settings_label = format!("{}Settings", icons.settings_prefix());
        let full_w = soft_pill_width(&settings_label, app.settings.open, badge_icons);
        let (fg, bg, bold) = if app.settings.open {
            (Color::Black, Color::Yellow, true)
        } else {
            (Color::Yellow, Color::Reset, false)
        };
        let line = if layout.settings_button_rect.width >= full_w {
            Line::from(soft_pill_spans(
                &settings_label,
                fg,
                bg,
                bold,
                app.settings.open,
                badge_icons,
            ))
        } else {
            let mut style = Style::default().fg(fg).bg(bg);
            if bold {
                style = style.add_modifier(Modifier::BOLD);
            }
            Line::from(Span::styled(
                take_cols(
                    &format!(" {settings_label} "),
                    usize::from(layout.settings_button_rect.width),
                ),
                style,
            ))
        };
        frame.render_widget(Paragraph::new(line), layout.settings_button_rect);
    }
}

/// Renders the persistent `F8` degraded-config warning banner when `ConfigStatus::Degraded`.
pub fn render_degraded_banner(frame: &mut Frame<'_>, app: &WorkbenchApp, area: Rect) {
    let detail = match &app.config_status {
        ConfigStatus::Degraded(diag) => format!(
            " F8 RECOVERY: Config degraded ({}) - using fallback defaults. Press F8 to resolve.",
            diag.message
        ),
        _ => String::from(" F8 RECOVERY: Config degraded - using fallback defaults."),
    };
    let banner = Paragraph::new(detail).style(
        Style::default()
            .fg(Color::Black)
            .bg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    );
    frame.render_widget(banner, area);
}

/// Renders middle workspace `[2]` Main Pane (Gallery / Window Title Editor / Tab placeholders)
/// and `[3]` Schema-driven Property Inspector.
pub fn render_middle_workspace(
    frame: &mut Frame<'_>,
    app: &mut WorkbenchApp,
    layout: &WorkbenchLayout,
) {
    app.title_strip_rect = None;
    app.title_strip_spans.clear();

    let main_focused = app.focused_section == WorkbenchSection::MainPane;
    let main_border = section_border_style(main_focused);
    let main_title = format!(" 2 {} ", app.active_tab.label());
    let main_block = rounded_block(main_title, main_border);
    let main_inner = main_block.inner(layout.main_pane);
    frame.render_widget(main_block, layout.main_pane);

    match app.active_tab {
        WorkbenchTab::StatusLine => {
            render_gallery(frame, app, main_inner, layout.gallery_columns);
        }
        WorkbenchTab::WindowTitle => {
            if main_inner.height >= 6 {
                let strip_h = 3u16;
                let strip_box = Rect {
                    x: main_inner.x,
                    y: main_inner.y,
                    width: main_inner.width,
                    height: strip_h,
                };
                render_window_title_strip(frame, app, strip_box);
                let gallery_area = Rect {
                    x: main_inner.x,
                    y: main_inner.y.saturating_add(strip_h),
                    width: main_inner.width,
                    height: main_inner.height.saturating_sub(strip_h),
                };
                render_gallery(frame, app, gallery_area, layout.gallery_columns);
            } else {
                render_gallery(frame, app, main_inner, layout.gallery_columns);
            }
        }
        WorkbenchTab::Themes => {
            render_themes_pane(frame, app, main_inner);
        }
        WorkbenchTab::Host => {
            render_host_pane(frame, app, main_inner);
        }
    }

    if let Some(insp_rect) = layout.inspector_pane {
        if layout.mode.uses_overlay_inspector() {
            frame.render_widget(Clear, insp_rect);
        }
        let insp_focused = app.focused_section == WorkbenchSection::Inspector;
        let insp_title = match app.active_tab {
            WorkbenchTab::Themes => " 3 Theme Details ",
            WorkbenchTab::Host => " 3 Host Diagnostics ",
            _ if layout.mode.uses_overlay_inspector() => " 3 Inspector Overlay (Esc/Tab) ",
            _ => " 3 Property Inspector ",
        };
        let insp_block = rounded_block(insp_title, section_border_style(insp_focused));
        let insp_inner = insp_block.inner(insp_rect);
        frame.render_widget(insp_block, insp_rect);
        match app.active_tab {
            WorkbenchTab::Themes => render_themes_details(frame, app, insp_inner),
            WorkbenchTab::Host => render_host_details(frame, app, insp_inner),
            _ => render_inspector(frame, app, insp_inner),
        }
    }
}

fn render_window_title_strip(frame: &mut Frame<'_>, app: &mut WorkbenchApp, area: Rect) {
    let sep_display = app
        .config
        .title
        .separator
        .as_deref()
        .unwrap_or(DEFAULT_TITLE_SEPARATOR);
    let max_display = app
        .config
        .title
        .max_length
        .map_or_else(|| "none".to_owned(), |n| n.to_string());
    let title = format!(" Window Title Strip (sep={sep_display:?}, max={max_display}) ");
    let block = rounded_block(title, Style::default().fg(Color::Yellow));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    app.title_strip_rect = Some(inner);
    let icons = app.icons();
    let ctx = app.mock_scenario.build_context();
    let hover_feedback = app.prefs().hover_feedback;
    let mut cursor_x = inner.x;
    let right = inner.right();
    let mut spans = Vec::new();

    for (idx, inst) in app.config.title.widgets.iter().enumerate() {
        if idx > 0 {
            let sep_str = " ";
            if cursor_x < right {
                spans.push(Span::raw(sep_str));
                cursor_x = cursor_x.saturating_add(1);
            }
        }
        let g = GlobalConfig {
            default_padding: PaddingSpec::uniform(0),
            ..GlobalConfig::default()
        };
        let cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![inst.clone()],
                ..LineConfig::default()
            }],
            globals: g,
            ..Config::default()
        };
        let rendered = app.render_engine.render_status_line(
            &cfg,
            &ctx,
            &app.render_options.clone().with_terminal_width(40),
        );
        let preview = rendered
            .lines
            .first()
            .map(|l| sanitize_title_text(&l.plain))
            .unwrap_or_default();
        let hidden = preview.is_empty();
        let raw_label = if hidden {
            format!("{}:{} (hidden)", idx + 1, inst.widget_type)
        } else {
            format!("{}:{}", idx + 1, preview)
        };
        let w = soft_pill_width(&raw_label, true, icons);
        let end_x = cursor_x.saturating_add(w).min(right);
        if end_x > cursor_x {
            app.title_strip_spans.push(TitleHitSpan {
                widget_index: idx,
                widget_type: inst.widget_type.clone(),
                start_col: cursor_x,
                end_col: end_x,
                row: inner.y,
                hidden,
            });
        }
        cursor_x = end_x;

        let feedback = app
            .interaction
            .feedback_for_title_widget(idx, hover_feedback);
        let selected = app.selected_title_widget == Some(idx);
        let chip_spec = match feedback {
            Some(CellFeedback::Active) => Some((Color::Black, Color::Green, true)),
            Some(CellFeedback::Swap) => Some((Color::Black, Color::Yellow, true)),
            Some(CellFeedback::Place) => Some((Color::Black, Color::Cyan, true)),
            None if selected => Some((Color::Cyan, Color::DarkGray, true)),
            None if hidden => None,
            None => Some((Color::White, Color::DarkGray, false)),
        };
        if let Some((fg, bg, bold)) = chip_spec {
            spans.extend(soft_pill_spans(&raw_label, fg, bg, bold, true, icons));
        } else {
            spans.push(Span::styled(
                format!(" {raw_label} "),
                Style::default().fg(Color::DarkGray),
            ));
        }
    }

    if let Some(slot_idx) = app.interaction.place_slot_for_title(hover_feedback) {
        spans.push(Span::raw(" "));
        spans.extend(soft_pill_spans(
            &format!("PLACE @ {}", slot_idx + 1),
            Color::Black,
            Color::Green,
            true,
            true,
            icons,
        ));
    } else if app.config.title.widgets.is_empty() {
        spans.push(Span::styled(
            "(empty title - click Gallery tile then click here to place)",
            Style::default().fg(Color::DarkGray),
        ));
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), inner);
}

/// Renders `4 Live Preview` / `4 Title Preview` dock including mock cycle controls,
/// clickable Reference toggle pill, optional dimmed read-only Reference row(s), line actions,
/// and tab-isolated live preview.
pub fn render_bottom_preview(
    frame: &mut Frame<'_>,
    app: &mut WorkbenchApp,
    layout: &WorkbenchLayout,
) {
    let bottom_focused = app.focused_section == WorkbenchSection::BottomBar;
    let border_style = section_border_style(bottom_focused);
    let block = rounded_block_plain(border_style);
    frame.render_widget(block, layout.bottom_bar);

    render_bottom_header(frame, app, layout, border_style);

    app.title_bar_spans.clear();
    if let Some(title_rect) = layout.title_preview_rect {
        render_title_bar(frame, app, title_rect);
    }

    if let Some(div_rect) = layout.ref_divider_rect {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "\u{2500}".repeat(usize::from(div_rect.width)),
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(Modifier::DIM),
            )),
            div_rect,
        );
    }

    render_reference_rows(frame, app, layout);

    let icons = app.icons();
    let level = app.resolved_color_level();
    let hover_feedback = app.prefs().hover_feedback;
    let ratatui_lines = rendered_status_line_to_ratatui_lines(&app.last_rendered_status, level);

    for (idx, line_rect) in layout.preview_line_rects.iter().enumerate() {
        let mut line = ratatui_lines.get(idx).cloned().unwrap_or_default();

        // Highlight active/swap/place widget runs without changing `plain` text characters.
        if let Some(rendered_line) = app.last_rendered_status.lines.get(idx) {
            line = apply_line_interaction_styles(rendered_line, line, app, idx, hover_feedback);
            if let Some(slot_idx) = app.interaction.place_slot_for_line(idx, hover_feedback)
                && rendered_line.plain.is_empty()
            {
                line = Line::from(soft_pill_spans(
                    &format!("PLACE @ slot {}", slot_idx + 1),
                    Color::Black,
                    Color::Green,
                    true,
                    true,
                    icons,
                ));
            }
        }

        frame.render_widget(Paragraph::new(line), *line_rect);
    }
}

fn render_reference_rows(
    frame: &mut Frame<'_>,
    app: &WorkbenchApp,
    layout: &WorkbenchLayout,
) {
    if layout.ref_preview_rects.is_empty() {
        return;
    }
    let dim_label = Style::default()
        .fg(Color::DarkGray)
        .add_modifier(Modifier::DIM);
    let dim_val = Style::default().fg(Color::Gray).add_modifier(Modifier::DIM);

    match layout.preview_mode {
        PreviewDockMode::StatusLine { .. } => {
            if let Some(rect) = layout.ref_preview_rects.first() {
                let raw = if app.last_rendered_title.text.is_empty() {
                    "(empty)"
                } else {
                    app.last_rendered_title.text.as_str()
                };
                let prefix = "Ref Title \u{2502} ";
                let prefix_w = display_width_plain(prefix);
                let avail_w = usize::from(rect.width).saturating_sub(prefix_w);
                let line = Line::from(vec![
                    Span::styled(prefix, dim_label),
                    Span::styled(take_cols(raw, avail_w), dim_val),
                ]);
                frame.render_widget(Paragraph::new(line), *rect);
            }
        }
        PreviewDockMode::WindowTitle { .. } => {
            let prefix = "Ref Bar \u{2502} ";
            let prefix_w = display_width_plain(prefix);
            for (idx, rect) in layout.ref_preview_rects.iter().enumerate() {
                let plain = app
                    .last_rendered_status
                    .lines
                    .get(idx)
                    .map_or("", |l| l.plain.as_str());
                let raw = if plain.is_empty() { "(empty)" } else { plain };
                let avail_w = usize::from(rect.width).saturating_sub(prefix_w);
                let line = Line::from(vec![
                    Span::styled(prefix, dim_label),
                    Span::styled(take_cols(raw, avail_w), dim_val),
                ]);
                frame.render_widget(Paragraph::new(line), *rect);
            }
        }
    }
}

fn apply_line_interaction_styles(
    rendered: &crate::render::RenderedLine,
    original: Line<'static>,
    app: &WorkbenchApp,
    line_index: usize,
    hover_feedback: bool,
) -> Line<'static> {
    if rendered.styled_runs.is_empty() {
        return original;
    }
    let spans: Vec<Span<'static>> = rendered
        .styled_runs
        .iter()
        .zip(original.spans)
        .map(|(run, span)| {
            let Some(widget_idx) = run.widget_index else {
                return span;
            };
            let feedback =
                app.interaction
                    .feedback_for_bar_widget(line_index, widget_idx, hover_feedback);
            let selected = app.focused_section == WorkbenchSection::BottomBar
                && app.selected_bar_widget == Some((line_index, widget_idx));
            let style = match feedback {
                Some(CellFeedback::Active) => span
                    .style
                    .fg(Color::Black)
                    .bg(Color::Green)
                    .remove_modifier(Modifier::DIM)
                    .add_modifier(Modifier::BOLD),
                Some(CellFeedback::Swap) => span
                    .style
                    .fg(Color::Black)
                    .bg(Color::Yellow)
                    .remove_modifier(Modifier::DIM)
                    .add_modifier(Modifier::BOLD),
                Some(CellFeedback::Place) => span
                    .style
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .remove_modifier(Modifier::DIM)
                    .add_modifier(Modifier::BOLD),
                None if selected => span
                    .style
                    .remove_modifier(Modifier::DIM)
                    .add_modifier(Modifier::UNDERLINED | Modifier::BOLD),
                None => span.style,
            };
            Span::styled(span.content, style)
        })
        .collect();
    Line::from(spans)
}

fn render_bottom_header(
    frame: &mut Frame<'_>,
    app: &WorkbenchApp,
    layout: &WorkbenchLayout,
    border_style: Style,
) {
    let header = layout.bottom_header;
    if header.width < 4 {
        return;
    }

    let first_btn_x = layout
        .line_action_rects
        .first()
        .map_or(header.right().saturating_sub(1), |(_, r)| r.x);

    let title_rect = layout.bottom_header_title_rect();
    if title_rect.width > 0 {
        let raw_title = match layout.preview_mode {
            PreviewDockMode::StatusLine { .. } => {
                if title_rect.width >= 23 {
                    format!(
                        "─ 4 Live Preview ({}/{}) ",
                        app.selected_line
                            .saturating_add(1)
                            .min(app.config.lines.len().max(1)),
                        app.config.lines.len()
                    )
                } else if title_rect.width >= 17 {
                    String::from("─ 4 Live Preview ")
                } else if title_rect.width >= 12 {
                    String::from("─ 4 Preview ")
                } else {
                    String::from("─ 4 ")
                }
            }
            PreviewDockMode::WindowTitle { .. } => {
                if title_rect.width >= 18 {
                    String::from("─ 4 Title Preview ")
                } else if title_rect.width >= 10 {
                    String::from("─ 4 Title ")
                } else {
                    String::from("─ 4 ")
                }
            }
        };
        let title_text = take_cols(&raw_title, usize::from(title_rect.width));
        frame.render_widget(
            Paragraph::new(Span::styled(title_text, border_style)),
            title_rect,
        );
    }

    // Mock cycle selector: "Mock: ‹  Working   ›" (or compact "‹ Working  ›").
    let badge_icons = app.icons();
    if let Some(prefix_rect) = layout.bottom_header_mock_prefix_rect() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "Mock: ",
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(Modifier::BOLD),
            )),
            prefix_rect,
        );
    }
    let arrow_style = Style::default()
        .fg(Color::Yellow)
        .add_modifier(Modifier::BOLD);
    let scenario_style = Style::default()
        .fg(Color::Black)
        .bg(Color::Yellow)
        .add_modifier(Modifier::BOLD);
    if layout.mock_prev_rect.width > 0 {
        frame.render_widget(
            Paragraph::new(Span::styled("\u{2039}", arrow_style)),
            layout.mock_prev_rect,
        );
    }
    if layout.mock_badge_rect.width > 0 {
        let w = usize::from(layout.mock_badge_rect.width);
        let name = app.mock_scenario.display_name();
        if w >= 4 {
            let inner_w = w - 2;
            let formatted = if display_width_plain(name) > inner_w {
                take_cols(name, inner_w)
            } else {
                format!("{name:^inner_w$}")
            };
            frame.render_widget(
                Paragraph::new(Line::from(soft_pill_spans(
                    &formatted,
                    Color::Black,
                    Color::Yellow,
                    true,
                    true,
                    badge_icons,
                ))),
                layout.mock_badge_rect,
            );
        } else {
            frame.render_widget(
                Paragraph::new(Span::styled(take_cols(name, w), scenario_style)),
                layout.mock_badge_rect,
            );
        }
    }
    if layout.mock_next_rect.width > 0 {
        frame.render_widget(
            Paragraph::new(Span::styled("\u{203a}", arrow_style)),
            layout.mock_next_rect,
        );
    }

    if layout.ref_toggle_rect.width > 0 {
        let label = ref_toggle_label(layout.preview_mode, layout.ref_toggle_rect.width);
        let (fg, bg, bold) = match layout.preview_mode {
            PreviewDockMode::StatusLine {
                show_title_ref: true,
                auto_ref: true,
            } => (Color::Black, Color::Yellow, true),
            PreviewDockMode::StatusLine {
                show_title_ref: true,
                auto_ref: false,
            }
            | PreviewDockMode::WindowTitle { show_bar_ref: true } => {
                (Color::Black, Color::Green, true)
            }
            _ => (Color::White, Color::DarkGray, false),
        };
        let needed_w = soft_pill_width(label, true, badge_icons);
        let line = if !label.is_empty() && layout.ref_toggle_rect.width >= needed_w {
            Line::from(soft_pill_spans(label, fg, bg, bold, true, badge_icons))
        } else {
            let mut style = Style::default().fg(fg).bg(bg);
            if bold {
                style = style.add_modifier(Modifier::BOLD);
            }
            Line::from(Span::styled(
                take_cols(label, usize::from(layout.ref_toggle_rect.width)),
                style,
            ))
        };
        frame.render_widget(Paragraph::new(line), layout.ref_toggle_rect);
    }

    if layout.edit_mode_toggle_rect.width > 0 {
        let label = edit_mode_toggle_label(
            app.preview_edit_mode,
            layout.edit_mode_toggle_rect.width,
        );
        let (fg, bg, bold) = if app.preview_edit_mode {
            (Color::Black, Color::Cyan, true)
        } else {
            (Color::White, Color::DarkGray, false)
        };
        let needed_w = soft_pill_width(label, true, badge_icons);
        if !label.is_empty() && layout.edit_mode_toggle_rect.width >= needed_w {
            let pill_rect = Rect {
                x: layout.edit_mode_toggle_rect.x,
                y: layout.edit_mode_toggle_rect.y,
                width: needed_w,
                height: 1,
            };
            frame.render_widget(
                Paragraph::new(Line::from(soft_pill_spans(
                    label,
                    fg,
                    bg,
                    bold,
                    true,
                    badge_icons,
                ))),
                pill_rect,
            );
        } else {
            let mut style = Style::default().fg(fg).bg(bg);
            if bold {
                style = style.add_modifier(Modifier::BOLD);
            }
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    take_cols(label, usize::from(layout.edit_mode_toggle_rect.width)),
                    style,
                ))),
                layout.edit_mode_toggle_rect,
            );
        }
    }

    // Surface ACTIVE / SWAP / PLACE or PREVIEW: <name> soft pill in any remaining gap.
    if let Some((badge_label, fg, bg)) = active_header_badge_spec(app) {
        let badge_start_x = if layout.edit_mode_toggle_rect.width > 0 {
            layout.edit_mode_toggle_rect.right()
        } else if layout.ref_toggle_rect.width > 0 {
            layout.ref_toggle_rect.right()
        } else if layout.mock_next_rect.width > 0 {
            layout.mock_next_rect.right()
        } else {
            title_rect.right()
        };
        let avail = first_btn_x.saturating_sub(badge_start_x);
        let capped_w = soft_pill_width(&badge_label, true, badge_icons);
        let plain_w = soft_pill_width(&badge_label, false, badge_icons);
        if avail >= capped_w.saturating_add(1) && capped_w > 0 {
            frame.render_widget(
                Paragraph::new(Line::from(soft_pill_spans(
                    &badge_label,
                    fg,
                    bg,
                    true,
                    true,
                    badge_icons,
                ))),
                Rect {
                    x: badge_start_x.saturating_add(1),
                    y: header.y,
                    width: capped_w,
                    height: 1,
                },
            );
        } else if avail >= plain_w.saturating_add(1) && plain_w > 0 {
            frame.render_widget(
                Paragraph::new(Line::from(soft_pill_spans(
                    &badge_label,
                    fg,
                    bg,
                    true,
                    false,
                    badge_icons,
                ))),
                Rect {
                    x: badge_start_x.saturating_add(1),
                    y: header.y,
                    width: plain_w,
                    height: 1,
                },
            );
        } else if avail >= 5 && !top_strip_fits_badge(layout, app, &badge_label, badge_icons) {
            let start_x = badge_start_x.saturating_add(1);
            let trimmed = take_cols(
                &format!(" {badge_label} "),
                usize::from(first_btn_x.saturating_sub(start_x)),
            );
            let w = u16::try_from(display_width_plain(&trimmed)).unwrap_or(0);
            if w > 0 {
                frame.render_widget(
                    Paragraph::new(Span::styled(
                        trimmed,
                        Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
                    )),
                    Rect {
                        x: start_x,
                        y: header.y,
                        width: w,
                        height: 1,
                    },
                );
            }
        }
    }

    let compact = header.width < 76;
    for (idx, &(action, rect)) in layout.line_action_rects.iter().enumerate() {
        if rect.width == 0 {
            continue;
        }
        if idx > 0 {
            let prev = layout.line_action_rects[idx - 1].1;
            if rect.x > prev.right() {
                let gap = Rect {
                    x: prev.right(),
                    y: header.y,
                    width: rect.x - prev.right(),
                    height: 1,
                };
                frame.render_widget(Paragraph::new(" ".repeat(usize::from(gap.width))), gap);
            }
        }
        let fg = match action {
            LineAction::AddLine => Color::Green,
            LineAction::RemoveLine => Color::LightRed,
            LineAction::CloneLine => Color::Cyan,
            LineAction::ClearLine => Color::Yellow,
        };
        let action_label = line_action_label(action, compact);
        let spans = soft_pill_spans(
            action_label,
            fg,
            Color::DarkGray,
            false,
            true,
            badge_icons,
        );
        frame.render_widget(Paragraph::new(Line::from(spans)), rect);
    }
}

fn active_header_badge_spec(app: &WorkbenchApp) -> Option<(String, Color, Color)> {
    interaction_header_badge_spec(app).or_else(|| {
        app.preview_badge().map(|b| {
            let clean = b
                .trim_start_matches('[')
                .trim_end_matches(']')
                .to_owned();
            (clean, Color::Black, Color::Yellow)
        })
    })
}

fn bottom_header_fits_badge(
    layout: &WorkbenchLayout,
    badge_label: &str,
    icons: TuiIcons,
) -> bool {
    let first_btn_x = layout
        .line_action_rects
        .first()
        .map_or(layout.bottom_header.right().saturating_sub(1), |(_, r)| r.x);
    let badge_start_x = if layout.edit_mode_toggle_rect.width > 0 {
        layout.edit_mode_toggle_rect.right()
    } else if layout.ref_toggle_rect.width > 0 {
        layout.ref_toggle_rect.right()
    } else if layout.mock_next_rect.width > 0 {
        layout.mock_next_rect.right()
    } else {
        layout.bottom_header_title_rect().right()
    };
    let avail = first_btn_x.saturating_sub(badge_start_x);
    let badge_w = soft_pill_width(badge_label, false, icons);
    avail >= badge_w.saturating_add(1) && badge_w > 0
}

fn top_strip_fits_badge(
    layout: &WorkbenchLayout,
    app: &WorkbenchApp,
    badge_label: &str,
    icons: TuiIcons,
) -> bool {
    let tabs_end_x = layout
        .tab_rects
        .iter()
        .filter(|(_, r)| r.width > 0)
        .map(|(_, r)| r.right())
        .max()
        .unwrap_or_else(|| layout.top_strip.x.saturating_add(4));
    let right_limit = if layout.settings_button_rect.width > 0 {
        layout.settings_button_rect.x
    } else {
        layout.top_strip.right()
    };
    let dirty_w = if app.is_dirty() { 2 } else { 0 };
    let gap = right_limit.saturating_sub(tabs_end_x.saturating_add(dirty_w));
    let badge_w = soft_pill_width(badge_label, false, icons);
    gap >= badge_w.saturating_add(1)
}

fn interaction_header_badge_spec(app: &WorkbenchApp) -> Option<(String, Color, Color)> {
    use crate::tui::interaction::{ActiveItem, HoverTarget};

    let hover_feedback = app.prefs().hover_feedback;
    let active = app.interaction.active.as_ref()?;
    if hover_feedback {
        match (active, &app.interaction.hover) {
            (
                ActiveItem::BarWidget {
                    line_index: a_l,
                    widget_index: a_w,
                },
                HoverTarget::BarWidget {
                    line_index: h_l,
                    widget_index: h_w,
                },
            ) if a_l != h_l || a_w != h_w => {
                return Some(("SWAP".to_owned(), Color::Black, Color::Yellow));
            }
            (
                ActiveItem::TitleWidget { widget_index: a_w },
                HoverTarget::TitleWidget { widget_index: h_w },
            ) if a_w != h_w => {
                return Some(("SWAP".to_owned(), Color::Black, Color::Yellow));
            }
            (ActiveItem::BarWidget { .. }, HoverTarget::BarSlot { .. })
            | (ActiveItem::TitleWidget { .. }, HoverTarget::TitleSlot { .. })
            | (
                ActiveItem::GalleryWidget { .. },
                HoverTarget::BarSlot { .. }
                | HoverTarget::BarWidget { .. }
                | HoverTarget::TitleSlot { .. }
                | HoverTarget::TitleWidget { .. },
            ) => {
                return Some(("PLACE".to_owned(), Color::Black, Color::Green));
            }
            _ => {}
        }
    }

    Some(("ACTIVE".to_owned(), Color::Black, Color::Cyan))
}

/// Renders the 1-row `·`-delimited Footer shortcut bar.
pub fn render_footer(frame: &mut Frame<'_>, app: &WorkbenchApp, area: Rect) {
    let mut text = String::from(
        "1-4 Focus \u{00b7} hjkl Move \u{00b7} / Search \u{00b7} e Edit \u{00b7} v Ref \u{00b7} F4 Themes \u{00b7} F6/I/E \u{00b7} F7 Host \u{00b7} , Settings \u{00b7} ? Help \u{00b7} Ctrl+S \u{00b7} q Quit",
    );
    if let Some(msg) = &app.status_message {
        text = format!("{msg} \u{00b7} {text}");
    }
    let footer = Paragraph::new(text).style(Style::default().fg(Color::DarkGray));
    frame.render_widget(footer, area);
}

fn section_border_style(focused: bool) -> Style {
    if focused {
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    }
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::config::{Config, ConfigDiagnostic, ConfigDiagnosticKind};
    use crate::render::RenderOptions;

    fn render_to_string(app: &mut WorkbenchApp, width: u16, height: u16) -> String {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).expect("create TestBackend");
        terminal
            .draw(|f| {
                let area = f.area();
                let preview_mode = app.preview_dock_mode();
                let nerd_font = app.resolved_nerd_font();
                let prelim = WorkbenchLayout::compute_for_frame(
                    area,
                    app.config_status.is_degraded(),
                    app.inspector_overlay_open,
                    app.config.lines.len().max(1),
                    preview_mode,
                    nerd_font,
                );
                app.refresh_previews(prelim.preview_inner.width.max(1));
                let layout = WorkbenchLayout::compute_for_frame(
                    area,
                    app.config_status.is_degraded(),
                    app.inspector_overlay_open,
                    app.last_rendered_status.lines.len().max(1),
                    preview_mode,
                    nerd_font,
                );
                app.last_layout = Some(layout.clone());
                render_chrome(f, app, &layout);
            })
            .expect("draw frame");

        let buf = terminal.backend().buffer();
        (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn chrome_renders_title_tabs_mocks_bottom_actions_footer_and_degraded_banner() {
        let mut app = WorkbenchApp::new(
            Config::default(),
            None,
            ConfigStatus::Degraded(ConfigDiagnostic {
                path: std::path::PathBuf::from("/tmp/bad.json"),
                kind: ConfigDiagnosticKind::ParseError,
                message: String::from("invalid JSON"),
                requires_overwrite_confirmation: true,
                piped_badge: "[!CFG]",
            }),
            RenderOptions::default(),
        );
        app.add_line(); // Mark dirty too.

        let text = render_to_string(&mut app, 120, 35);
        assert!(text.contains(" 1 "));
        assert!(text.contains(" Status Line "));
        assert!(text.contains(" Window Title "));
        assert!(text.contains(" Themes "));
        assert!(text.contains(" Host: agy "));
        assert!(text.contains(" Settings "));
        assert!(!text.contains("[1]"));
        assert!(!text.contains("[Status Line]"));
        assert!(!text.contains("[Settings]"));
        assert!(text.contains("•"));
        assert!(text.contains("F8 RECOVERY"));
        assert!(text.contains("╭ 2 Status Line "));
        assert!(text.contains("╭ 3 Property Inspector "));
        assert!(!text.contains("Medium Split (2-col)"));
        assert!(text.contains("4 Live Preview"));
        assert!(text.contains("○ Title Ref"));
        assert!(text.contains("Mock: ‹"));
        assert!(text.contains("›"));
        assert!(text.contains("Working"));
        assert!(!text.contains("Title:"));
        assert!(!text.contains("Ref Title │"));
        assert!(text.contains(" +Line "));
        assert!(text.contains(" -Line "));
        assert!(text.contains(" Clone "));
        assert!(text.contains(" Clear "));
        assert!(!text.contains("[+Line]"));
        assert!(text.contains("1-4 Focus · hjkl Move"));
        assert!(text.contains("v Ref"));
        assert!(text.contains("q Quit"));
        assert!(text.contains("╭"));
        assert!(text.contains("╮"));
        assert!(text.contains("╰"));
        assert!(text.contains("╯"));

        // Toggling Reference ON renders dimmed Ref Title │ ... without populating title_bar_spans.
        app.toggle_preview_reference();
        let ref_text = render_to_string(&mut app, 120, 35);
        assert!(ref_text.contains("● Title Ref"));
        assert!(ref_text.contains("Ref Title │"));
        assert!(app.title_bar_spans.is_empty());

        // Switching to WindowTitle renders 4 Title Preview + rounded Window Title Strip + clickable Title: + dimmed Ref Bar │ ...
        app.set_tab(WorkbenchTab::WindowTitle);
        let title_ref_text = render_to_string(&mut app, 120, 35);
        assert!(title_ref_text.contains("4 Title Preview"));
        assert!(title_ref_text.contains("● Bar Ref"));
        assert!(title_ref_text.contains("Title:"));
        assert!(title_ref_text.contains("Ref Bar │"));
        assert!(title_ref_text.contains("╭ Window Title Strip"));
        assert!(!app.title_bar_spans.is_empty());
    }

    #[test]
    fn nerd_font_top_strip_renders_rounded_pill_caps_and_aligns_hit_rects() {
        use crate::config::NerdFontMode;

        let mut app = WorkbenchApp::new(
            Config::default(),
            None,
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        );
        app.config.globals.nerd_font = NerdFontMode::On;

        let backend = TestBackend::new(120, 35);
        let mut terminal = Terminal::new(backend).expect("create TestBackend");
        terminal
            .draw(|f| {
                let area = f.area();
                let preview_mode = app.preview_dock_mode();
                let nerd_font = app.resolved_nerd_font();
                let layout = WorkbenchLayout::compute_for_frame(
                    area,
                    false,
                    false,
                    1,
                    preview_mode,
                    nerd_font,
                );
                app.refresh_previews(layout.preview_inner.width.max(1));
                app.last_layout = Some(layout.clone());
                render_chrome(f, &mut app, &layout);
            })
            .expect("draw frame");

        let layout = app.last_layout.as_ref().expect("layout");
        assert!(layout.show_tab_icons);
        let buf = terminal.backend().buffer();
        let active_rect = layout
            .tab_rects
            .iter()
            .find(|(t, _)| *t == WorkbenchTab::StatusLine)
            .expect("StatusLine rect")
            .1;
        assert_eq!(buf[(active_rect.x, active_rect.y)].symbol(), "\u{e0b6}");
        assert_eq!(
            buf[(active_rect.right().saturating_sub(1), active_rect.y)].symbol(),
            "\u{e0b4}"
        );
        assert_eq!(
            layout.hit_test_tab(active_rect.x, active_rect.y),
            Some(WorkbenchTab::StatusLine)
        );
        assert_eq!(
            layout.hit_test_tab(active_rect.right().saturating_sub(1), active_rect.y),
            Some(WorkbenchTab::StatusLine)
        );

        let settings_rect = layout.settings_button_rect;
        let settings_rendered: String = (settings_rect.x..settings_rect.right())
            .map(|x| buf[(x, settings_rect.y)].symbol())
            .collect();
        assert_eq!(settings_rendered, " \u{f013} Settings ");
    }

    #[test]
    fn nerd_font_tight_caps_cover_top_strip_mock_ref_toolbar_and_title_strip() {
        use crate::config::NerdFontMode;
        use crate::tui::interaction::ActiveItem;
        use crate::widgets::MockScenario;

        let render_buf = |app: &mut WorkbenchApp, w: u16, h: u16| {
            let backend = TestBackend::new(w, h);
            let mut terminal = Terminal::new(backend).expect("create TestBackend");
            terminal
                .draw(|f| {
                    let area = f.area();
                    let preview_mode = app.preview_dock_mode();
                    let nerd_font = app.resolved_nerd_font();
                    let layout = WorkbenchLayout::compute_for_frame(
                        area,
                        false,
                        false,
                        app.config.lines.len().max(1),
                        preview_mode,
                        nerd_font,
                    );
                    app.refresh_previews(layout.preview_inner.width.max(1));
                    app.last_layout = Some(layout.clone());
                    render_chrome(f, app, &layout);
                })
                .expect("draw frame");
            terminal.backend().buffer().clone()
        };

        let mut app = WorkbenchApp::new(
            Config::default(),
            None,
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        );
        app.config.globals.nerd_font = NerdFontMode::On;
        app.settings.open = true;

        // 120x35: `1` pill, active tab, open `Settings`, fixed 22-col `Mock`, `Ref`, and `+Line`/`-Line`/`Clone`/`Clear`.
        let buf = render_buf(&mut app, 120, 35);
        let layout = app.last_layout.clone().expect("layout");
        assert_eq!(buf[(0, 0)].symbol(), "\u{e0b6}");
        assert_eq!(buf[(1, 0)].symbol(), "1");
        assert_eq!(buf[(2, 0)].symbol(), "\u{e0b4}");

        let settings_r = layout.settings_button_rect;
        assert_eq!(buf[(settings_r.x, settings_r.y)].symbol(), "\u{e0b6}");
        assert_eq!(
            buf[(settings_r.right() - 1, settings_r.y)].symbol(),
            "\u{e0b4}"
        );

        // High Context (12 cols) fits tightly inside the fixed 14-col Mock badge.
        app.mock_scenario = MockScenario::HighContext;
        app.settings.open = false;
        let hc_buf = render_buf(&mut app, 120, 35);
        let hc_layout = app.last_layout.clone().expect("layout");
        assert_eq!(hc_layout.mock_prev_rect.width, 1);
        assert_eq!(hc_layout.mock_badge_rect.width, 14);
        assert_eq!(hc_layout.mock_next_rect.width, 1);
        let mock_rendered: String = (hc_layout.mock_badge_rect.x..hc_layout.mock_badge_rect.right())
            .map(|x| hc_buf[(x, hc_layout.mock_badge_rect.y)].symbol())
            .collect();
        assert_eq!(mock_rendered, "\u{e0b6}High Context\u{e0b4}");

        let ref_r = hc_layout.ref_toggle_rect;
        assert_eq!(hc_buf[(ref_r.x, ref_r.y)].symbol(), "\u{e0b6}");
        assert_eq!(hc_buf[(ref_r.right() - 1, ref_r.y)].symbol(), "\u{e0b4}");

        for &(_, btn_r) in &hc_layout.line_action_rects {
            assert_eq!(hc_buf[(btn_r.x, btn_r.y)].symbol(), "\u{e0b6}");
            assert_eq!(hc_buf[(btn_r.right() - 1, btn_r.y)].symbol(), "\u{e0b4}");
        }

        // Compact 60x20: compact `+L`/`-L`/`Cl`/`X` and compact Mock badge carry tight caps.
        let buf_60 = render_buf(&mut app, 60, 20);
        let layout_60 = app.last_layout.clone().expect("layout 60");
        assert_eq!(
            buf_60[(layout_60.mock_badge_rect.x, layout_60.mock_badge_rect.y)].symbol(),
            "\u{e0b6}"
        );
        assert_eq!(
            buf_60[(
                layout_60.mock_badge_rect.right() - 1,
                layout_60.mock_badge_rect.y
            )]
            .symbol(),
            "\u{e0b4}"
        );
        for &(_, btn_r) in &layout_60.line_action_rects {
            assert_eq!(buf_60[(btn_r.x, btn_r.y)].symbol(), "\u{e0b6}");
            assert_eq!(buf_60[(btn_r.right() - 1, btn_r.y)].symbol(), "\u{e0b4}");
        }

        // Ultra-narrow 40x12: 2-col `○R` ref toggle omits caps cleanly.
        let buf_40 = render_buf(&mut app, 40, 12);
        let layout_40 = app.last_layout.clone().expect("layout 40");
        let ref_40 = layout_40.ref_toggle_rect;
        if ref_40.width == 2 {
            let ref_40_str: String = (ref_40.x..ref_40.right())
                .map(|x| buf_40[(x, ref_40.y)].symbol())
                .collect();
            assert_eq!(ref_40_str, "○R");
        }

        // WindowTitle strip chips use tight rounded caps when Nerd Font is ON, plain when OFF.
        app.set_tab(WorkbenchTab::WindowTitle);
        app.interaction.active = Some(ActiveItem::GalleryWidget {
            widget_type: widget_ids::MODEL.to_owned(),
        });
        let wt_nf = render_buf(&mut app, 120, 35);
        let first_chip = app.title_strip_spans.first().expect("title chip").clone();
        if !first_chip.hidden {
            assert_eq!(wt_nf[(first_chip.start_col, first_chip.row)].symbol(), "\u{e0b6}");
            assert_eq!(
                wt_nf[(first_chip.end_col - 1, first_chip.row)].symbol(),
                "\u{e0b4}"
            );
        }

        app.config.globals.nerd_font = NerdFontMode::Off;
        let wt_off = render_buf(&mut app, 120, 35);
        let wt_off_text: String = (0..wt_off.area.height)
            .map(|y| {
                (0..wt_off.area.width)
                    .map(|x| wt_off[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<String>();
        assert!(!wt_off_text.contains('\u{e0b6}'));
        assert!(!wt_off_text.contains('\u{e0b4}'));
    }

    #[test]
    fn too_small_viewport_renders_clean_resize_guard() {
        let mut app = WorkbenchApp::new(
            Config::default(),
            None,
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        );
        let text = render_to_string(&mut app, 36, 10);
        assert!(text.contains("Terminal too small (36x10)"));
        assert!(text.contains("40x12"));
    }

    #[test]
    fn color_picker_modal_keeps_live_preview_uncovered_when_tall_and_expands_at_40x12() {
        use crate::config::ColorSpec;
        use crate::tui::app::GlobalColorSlot;
        use crate::tui::color_picker::{ColorPickerTab, ColorPickerTarget};

        let mut app = WorkbenchApp::new(
            Config::default(),
            None,
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        );
        app.welcome.open = false;
        app.open_color_picker(
            ColorPickerTarget::Settings {
                slot: GlobalColorSlot::Fg,
                title: "Global Foreground".to_owned(),
            },
            Some(ColorSpec::Rgb {
                r: 0x89,
                g: 0xb4,
                b: 0xfa,
            }),
        );

        // Across 160x45, 120x35, 80x24, 60x20: middle_area.height >= 12 keeps [4] Live Preview uncovered.
        for (w, h) in [(160, 45), (120, 35), (80, 24), (60, 20)] {
            let text = render_to_string(&mut app, w, h);
            let layout = app.last_layout.as_ref().expect("layout");
            let modal = app.color_picker.layout_rects.window_rect;
            assert!(
                modal.bottom() <= layout.bottom_bar.y,
                "modal must not overlap [4] Live Preview at {w}x{h}"
            );
            assert!(text.contains("4 Live Preview") || text.contains("4 "));
            assert!(text.contains("Global Foreground"));
            assert!(text.contains("× Close"));
        }

        // At 40x12: modal expands cleanly with compact tab labels ("Swatches", "256", "RGB").
        app.color_picker.set_tab(ColorPickerTab::Truecolor);
        let compact_text = render_to_string(&mut app, 40, 12);
        assert_eq!(
            app.color_picker.layout_rects.window_rect,
            Rect::new(0, 0, 40, 12)
        );
        assert!(compact_text.contains("Swatches"));
        assert!(compact_text.contains(" 256 "));
        assert!(compact_text.contains(" RGB "));
    }
}
