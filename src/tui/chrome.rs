//! Live preview workbench chrome rendering (title bar, mode/mock strip, F8 banner,
//! middle workspace placeholder frames, bottom status line preview, footer, and resize guard).

use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use crate::config::ConfigStatus;
use crate::tui::app::{LineAction, WorkbenchApp, WorkbenchSection};
use crate::tui::layout::{LayoutMode, MIN_VIEWPORT_HEIGHT, MIN_VIEWPORT_WIDTH, WorkbenchLayout};
use crate::tui::render_bridge::rendered_status_line_to_ratatui_lines;
use crate::widgets::MockScenario;

/// Renders the entire workbench frame for `app` using pre-computed `layout`.
pub fn render_chrome(frame: &mut Frame<'_>, app: &WorkbenchApp, layout: &WorkbenchLayout) {
    if layout.mode == LayoutMode::TooSmall {
        render_too_small_guard(frame, layout.area);
        return;
    }

    render_title_bar(frame, app, layout.title_bar);
    render_top_strip(frame, app, layout);
    if let Some(banner_rect) = layout.degraded_banner {
        render_degraded_banner(frame, app, banner_rect);
    }
    render_middle_placeholders(frame, app, layout);
    render_bottom_preview(frame, app, layout);
    render_footer(frame, app, layout.footer);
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

/// Renders the top single-line Window Title preview (`--title` output for active `MockScenario`).
pub fn render_title_bar(frame: &mut Frame<'_>, app: &WorkbenchApp, area: Rect) {
    let label = Span::styled(
        "Title: ",
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    );
    let value = if app.last_rendered_title.text.is_empty() {
        Span::styled("(empty)", Style::default().fg(Color::DarkGray))
    } else {
        Span::styled(
            app.last_rendered_title.text.clone(),
            Style::default().fg(Color::White),
        )
    };
    let line = Line::from(vec![label, value]);
    let bar = Paragraph::new(line).style(Style::default().bg(Color::Black));
    frame.render_widget(bar, area);
}

/// Renders the 2-row Top Mode & Mock State strip (`[1]`, tabs, `[Settings]`, `Mock:` scenarios, `*`).
pub fn render_top_strip(frame: &mut Frame<'_>, app: &WorkbenchApp, layout: &WorkbenchLayout) {
    let top_focused = app.focused_section == WorkbenchSection::TopStrip;
    let badge_style = if top_focused {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    };

    // Row 1: [1] [Status Line] [Window Title] [Themes] [Host: agy]   [Settings]
    let mut row1_spans = vec![Span::styled("[1] ", badge_style)];
    for (idx, &(tab, _)) in layout.tab_rects.iter().enumerate() {
        if idx > 0 {
            row1_spans.push(Span::raw(" "));
        }
        let active = tab == app.active_tab;
        let style = if active {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Green)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };
        row1_spans.push(Span::styled(format!("[{}]", tab.label()), style));
    }

    let tabs_end_x = layout
        .tab_rects
        .last()
        .map_or(layout.top_strip_row1.x.saturating_add(4), |(_, r)| {
            r.right()
        });
    let gap = layout.settings_button_rect.x.saturating_sub(tabs_end_x);
    if gap > 0 {
        row1_spans.push(Span::raw(" ".repeat(usize::from(gap))));
    }
    row1_spans.push(Span::styled(
        "[Settings]",
        Style::default().fg(Color::Yellow),
    ));

    frame.render_widget(
        Paragraph::new(Line::from(row1_spans)),
        layout.top_strip_row1,
    );

    // Row 2: Mock: [Idle] [Working] [Tool Confirm] [High Context] [Error]  [*]
    let mut row2_spans = vec![Span::styled(
        "Mock: ",
        Style::default()
            .fg(Color::DarkGray)
            .add_modifier(Modifier::BOLD),
    )];
    for (idx, &scenario) in MockScenario::ALL.iter().enumerate() {
        if idx > 0 {
            row2_spans.push(Span::raw(" "));
        }
        let active = scenario == app.mock_scenario;
        let style = if active {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };
        row2_spans.push(Span::styled(
            format!("[{}]", scenario.display_name()),
            style,
        ));
    }
    if app.is_dirty() {
        row2_spans.push(Span::styled(
            " *",
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        ));
    }

    frame.render_widget(
        Paragraph::new(Line::from(row2_spans)),
        layout.top_strip_row2,
    );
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

/// Renders middle workspace `[2]` Main Pane and `[3]` Property Inspector placeholder frames.
pub fn render_middle_placeholders(
    frame: &mut Frame<'_>,
    app: &WorkbenchApp,
    layout: &WorkbenchLayout,
) {
    let main_focused = app.focused_section == WorkbenchSection::MainPane;
    let main_border = section_border_style(main_focused);
    let main_title = format!(" [2] {} ({}) ", app.active_tab.label(), layout.mode.label());
    let main_block = Block::default()
        .borders(Borders::ALL)
        .border_style(main_border)
        .title(main_title);

    let config_label = app
        .config_path
        .as_ref()
        .map_or_else(|| "<in-memory>".to_owned(), |p| p.display().to_string());
    let dirty_label = if app.is_dirty() { "dirty (*)" } else { "clean" };
    let overlay_hint = if layout.mode.uses_overlay_inspector() {
        " | Press [i] for Inspector overlay"
    } else {
        ""
    };
    let body_lines = vec![
        Line::from(format!(
            "Tab: {} | Scenario: {} ({}){}",
            app.active_tab.label(),
            app.mock_scenario.display_name(),
            app.mock_scenario.description(),
            overlay_hint
        )),
        Line::from(format!(
            "Config: {config_label} | State: {dirty_label} | Undo: {} Redo: {}",
            app.history.undo_len(),
            app.history.redo_len()
        )),
        Line::from(format!(
            "Gallery Columns: {} | Lines: {} | Selected Line: {}",
            layout.gallery_columns,
            app.config.lines.len(),
            app.selected_line.saturating_add(1)
        )),
    ];
    frame.render_widget(
        Paragraph::new(body_lines).block(main_block),
        layout.main_pane,
    );

    if let Some(insp_rect) = layout.inspector_pane {
        if layout.mode.uses_overlay_inspector() {
            frame.render_widget(Clear, insp_rect);
        }
        let insp_focused = app.focused_section == WorkbenchSection::Inspector;
        let insp_title = if layout.mode.uses_overlay_inspector() {
            " [3] Inspector Overlay (Esc/i) "
        } else {
            " [3] Property Inspector "
        };
        let insp_block = Block::default()
            .borders(Borders::ALL)
            .border_style(section_border_style(insp_focused))
            .title(insp_title);

        let widget_count = app
            .config
            .lines
            .get(app.selected_line)
            .map_or(0, |line| line.widgets.len());
        let insp_lines = vec![
            Line::from(format!(
                "Selected Line: {}/{}",
                app.selected_line
                    .saturating_add(1)
                    .min(app.config.lines.len().max(1)),
                app.config.lines.len()
            )),
            Line::from(format!("Widgets on Line: {widget_count}")),
            Line::from("Inspector controls arrive in Phase 2."),
        ];
        frame.render_widget(Paragraph::new(insp_lines).block(insp_block), insp_rect);
    }
}

/// Renders the Bottom Live Status Line preview (`[4]`) and `[+Line] [-Line] [Clone] [Clear]` actions.
pub fn render_bottom_preview(frame: &mut Frame<'_>, app: &WorkbenchApp, layout: &WorkbenchLayout) {
    let bottom_focused = app.focused_section == WorkbenchSection::BottomBar;
    let border_style = section_border_style(bottom_focused);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style);
    frame.render_widget(block, layout.bottom_bar);

    // Overlay deterministic header title + clickable line-action labels onto the top border row
    // so the visual positions match `layout.line_action_rects` 1:1.
    render_bottom_header(frame, app, layout, border_style);

    let level = app.resolved_color_level();
    let ratatui_lines = rendered_status_line_to_ratatui_lines(&app.last_rendered_status, level);

    for (idx, line_rect) in layout.preview_line_rects.iter().enumerate() {
        let line = ratatui_lines.get(idx).cloned().unwrap_or_default();
        frame.render_widget(Paragraph::new(line), *line_rect);
    }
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

    let full_title = format!(
        "─[4] Live Preview ({}/{}) ",
        app.selected_line
            .saturating_add(1)
            .min(app.config.lines.len().max(1)),
        app.config.lines.len()
    );
    let short_title = "─[4] ";
    let title_budget = usize::from(first_btn_x.saturating_sub(header.x.saturating_add(1)));
    let title_text = if full_title.chars().count() <= title_budget {
        full_title
    } else {
        short_title.chars().take(title_budget).collect()
    };

    if !title_text.is_empty() {
        let title_rect = Rect {
            x: header.x.saturating_add(1),
            y: header.y,
            width: u16::try_from(title_text.chars().count())
                .unwrap_or(0)
                .min(first_btn_x.saturating_sub(header.x.saturating_add(1))),
            height: 1,
        };
        frame.render_widget(
            Paragraph::new(Span::styled(title_text, border_style)),
            title_rect,
        );
    }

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
        let label = format!("[{}]", action.label());
        let style = match action {
            LineAction::AddLine => Style::default().fg(Color::Green),
            LineAction::RemoveLine => Style::default().fg(Color::LightRed),
            LineAction::CloneLine => Style::default().fg(Color::Cyan),
            LineAction::ClearLine => Style::default().fg(Color::Yellow),
        };
        frame.render_widget(Paragraph::new(Span::styled(label, style)), rect);
    }
}

/// Renders the 1-row Footer shortcut bar.
pub fn render_footer(frame: &mut Frame<'_>, app: &WorkbenchApp, area: Rect) {
    let mut text = String::from(
        "1-4 Focus | Tab Switch | m Mock | i Inspector | Ctrl+Z/Y Undo/Redo | + - c x Lines | q Quit",
    );
    if let Some(msg) = &app.status_message {
        text = format!("{msg} | {text}");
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
            .draw(|frame| {
                let area = frame.area();
                let prelim = WorkbenchLayout::compute(
                    area,
                    app.config_status.is_degraded(),
                    app.inspector_overlay_open,
                    app.config.lines.len().max(1),
                );
                app.refresh_previews(prelim.preview_inner.width.max(1));
                let layout = WorkbenchLayout::compute(
                    area,
                    app.config_status.is_degraded(),
                    app.inspector_overlay_open,
                    app.last_rendered_status.lines.len().max(1),
                );
                app.last_layout = Some(layout.clone());
                render_chrome(frame, app, &layout);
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
        assert!(text.contains("Title:"));
        assert!(text.contains("[Status Line]"));
        assert!(text.contains("[Window Title]"));
        assert!(text.contains("[Themes]"));
        assert!(text.contains("[Host: agy]"));
        assert!(text.contains("[Settings]"));
        assert!(text.contains("[Idle]"));
        assert!(text.contains("[Working]"));
        assert!(text.contains("[Tool Confirm]"));
        assert!(text.contains("[High Context]"));
        assert!(text.contains("[Error]"));
        assert!(text.contains("*"));
        assert!(text.contains("F8 RECOVERY"));
        assert!(text.contains("[+Line]"));
        assert!(text.contains("[-Line]"));
        assert!(text.contains("[Clone]"));
        assert!(text.contains("[Clear]"));
        assert!(text.contains("q Quit"));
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
}
