//! Shared UTF-8 "Option A Full Rounded + Soft Pills" TUI design system primitives.
//!
//! Centralizes rounded `BorderType::Rounded` containers, soft pill chips/tabs/badges (with
//! optional 1-cell Nerd Font rounded pill caps `\u{e0b6}`/`\u{e0b4}`), color-coded semantic
//! switches, check-circles, tri-state inherit indicators, section dividers, and `‹ ›` steppers.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders};

use crate::render::{display_width_plain, truncate_to_width};
use crate::tui::icons::TuiIcons;

/// Constructs a full-bordered `BorderType::Rounded` (`╭─╮╰─╯`) block with `title` and
/// `border_style`.
#[must_use]
pub fn rounded_block(title: impl Into<String>, border_style: Style) -> Block<'static> {
    rounded_block_plain(border_style).title(title.into())
}

/// Constructs an untitled full-bordered `BorderType::Rounded` (`╭─╮╰─╯`) block.
#[must_use]
pub fn rounded_block_plain(border_style: Style) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(border_style)
}

/// Builds a soft padded pill (`" <label> "`) optionally wrapped in 1-cell Nerd Font rounded pill
/// caps (`\u{e0b6}` / `\u{e0b4}`) when `capped_if_nerd && icons.enabled`.
///
/// The returned spans always have total terminal cell width equal to
/// [`soft_pill_width(label, capped_if_nerd, icons)`].
#[must_use]
pub fn soft_pill_spans(
    label: &str,
    fg: Color,
    bg: Color,
    bold: bool,
    capped_if_nerd: bool,
    icons: TuiIcons,
) -> Vec<Span<'static>> {
    let mut body_style = Style::default().fg(fg).bg(bg);
    if bold {
        body_style = body_style.add_modifier(Modifier::BOLD);
    }
    let body = Span::styled(format!(" {label} "), body_style);

    if capped_if_nerd && icons.enabled {
        let cap_style = Style::default().fg(bg);
        vec![
            Span::styled(icons.pill_left, cap_style),
            body,
            Span::styled(icons.pill_right, cap_style),
        ]
    } else {
        vec![body]
    }
}

/// Computes the exact terminal cell width produced by [`soft_pill_spans`] so mouse hit rects
/// remain aligned across Nerd Font ON and OFF modes.
#[must_use]
pub fn soft_pill_width(label: &str, capped_if_nerd: bool, icons: TuiIcons) -> u16 {
    let body_w = display_width_plain(label).saturating_add(2);
    let cap_w = if capped_if_nerd && icons.enabled {
        display_width_plain(icons.pill_left).saturating_add(display_width_plain(icons.pill_right))
    } else {
        0
    };
    u16::try_from(body_w.saturating_add(cap_w)).unwrap_or(u16::MAX)
}

/// Renders an unboxed soft action pill (`"( <label> )"`) without square brackets.
#[must_use]
pub fn action_pill_span(label: &str, fg: Color, bold: bool) -> Span<'static> {
    let mut style = Style::default().fg(fg);
    if bold {
        style = style.add_modifier(Modifier::BOLD);
    }
    Span::styled(format!("( {label} )"), style)
}

/// Renders a color-coded binary toggle switch (`(─●) On` / `\u{f205} On` in green+bold vs
/// `(○─) Off` / `\u{f204} Off` in dark gray+dim).
#[must_use]
pub fn semantic_switch_spans(
    on: bool,
    on_label: &str,
    off_label: &str,
    icons: TuiIcons,
) -> Vec<Span<'static>> {
    if on {
        let style = Style::default()
            .fg(Color::Green)
            .add_modifier(Modifier::BOLD);
        vec![
            Span::styled(icons.toggle_switch(true), style),
            Span::raw(" "),
            Span::styled(on_label.to_owned(), style),
        ]
    } else {
        let glyph_style = Style::default()
            .fg(Color::DarkGray)
            .add_modifier(Modifier::DIM);
        let label_style = Style::default().fg(Color::DarkGray);
        vec![
            Span::styled(icons.toggle_switch(false), glyph_style),
            Span::raw(" "),
            Span::styled(off_label.to_owned(), label_style),
        ]
    }
}

/// Renders a color-coded multi-select check-circle (`◉`/`\u{f058}` green+bold vs
/// `○`/`\u{f10c}` dark gray).
#[must_use]
pub fn semantic_check_circle_span(checked: bool, icons: TuiIcons) -> Span<'static> {
    if checked {
        Span::styled(
            icons.checkbox(true),
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(icons.checkbox(false), Style::default().fg(Color::DarkGray))
    }
}

/// Renders a tri-state boolean indicator (`◐ Inherit` in gray, `● On` in green+bold, or
/// `○ Off` in dark gray).
#[must_use]
pub fn semantic_tri_bool_span(value: Option<bool>, icons: TuiIcons) -> Span<'static> {
    match value {
        None => Span::styled(
            format!("{} Inherit", icons.tri_inherit),
            Style::default().fg(Color::Gray),
        ),
        Some(true) => Span::styled(
            "\u{25cf} On",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ),
        Some(false) => Span::styled("\u{25cb} Off", Style::default().fg(Color::DarkGray)),
    }
}

/// Builds a hairline section divider (`── Title ───`) filling exactly `width` terminal columns.
#[must_use]
pub fn section_divider_line(title: &str, width: usize) -> Line<'static> {
    if width == 0 {
        return Line::default();
    }
    let rule_style = Style::default().fg(Color::DarkGray);
    if title.is_empty() || width <= 3 {
        return Line::from(Span::styled("\u{2500}".repeat(width), rule_style));
    }

    let title_style = Style::default()
        .fg(Color::Cyan)
        .add_modifier(Modifier::BOLD);
    let title_w = display_width_plain(title);

    if width >= title_w.saturating_add(4) {
        let trail = width - (title_w + 4);
        return Line::from(vec![
            Span::styled("\u{2500}\u{2500} ", rule_style),
            Span::styled(title.to_owned(), title_style),
            Span::styled(format!(" {}", "\u{2500}".repeat(trail)), rule_style),
        ]);
    }

    if width == title_w + 3 {
        return Line::from(vec![
            Span::styled("\u{2500}\u{2500} ", rule_style),
            Span::styled(title.to_owned(), title_style),
        ]);
    }

    let budget = width - 3;
    let clipped = truncate_to_width(title, budget);
    let mut spans = vec![
        Span::styled("\u{2500}\u{2500} ", rule_style),
        Span::styled(clipped.text, title_style),
    ];
    let pad = budget.saturating_sub(clipped.width);
    if pad > 0 {
        spans.push(Span::styled("\u{2500}".repeat(pad), rule_style));
    }
    Line::from(spans)
}

/// Formats a soft stepper value (`"‹ <value> ›"`).
#[must_use]
pub fn stepper_text(value: &str) -> String {
    format!("\u{2039} {value} \u{203a}")
}

#[cfg(test)]
mod tests {
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use ratatui::widgets::Widget as _;

    use super::*;

    fn line_plain_text(line: &Line<'_>) -> String {
        line.spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect::<String>()
    }

    fn spans_plain_text(spans: &[Span<'_>]) -> String {
        spans.iter().map(|s| s.content.as_ref()).collect::<String>()
    }

    #[test]
    fn rounded_block_renders_rounded_corners_and_title() {
        let area = Rect::new(0, 0, 16, 4);
        let mut buf = Buffer::empty(area);
        let block = rounded_block(
            "2 Status",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );
        block.render(area, &mut buf);

        assert_eq!(buf[(0, 0)].symbol(), "╭");
        assert_eq!(buf[(15, 0)].symbol(), "╮");
        assert_eq!(buf[(0, 3)].symbol(), "╰");
        assert_eq!(buf[(15, 3)].symbol(), "╯");

        let top_row: String = (0..area.width).map(|x| buf[(x, 0)].symbol()).collect();
        assert!(top_row.contains("2 Status"));

        let mut plain_buf = Buffer::empty(area);
        rounded_block_plain(Style::default().fg(Color::DarkGray)).render(area, &mut plain_buf);
        assert_eq!(plain_buf[(0, 0)].symbol(), "╭");
        assert_eq!(plain_buf[(15, 0)].symbol(), "╮");
        assert_eq!(plain_buf[(0, 3)].symbol(), "╰");
        assert_eq!(plain_buf[(15, 3)].symbol(), "╯");
    }

    #[test]
    fn soft_pill_width_matches_display_width_under_nerd_font_off_and_on() {
        let utf8_icons = TuiIcons::for_nerd_font(false);
        let nf_icons = TuiIcons::for_nerd_font(true);

        for label in ["Status Line", "All (24)", "Apply", "Title Ref"] {
            let expected_base = display_width_plain(label);

            let utf8_capped = soft_pill_spans(label, Color::Black, Color::Cyan, true, true, utf8_icons);
            let utf8_text = spans_plain_text(&utf8_capped);
            assert_eq!(utf8_capped.len(), 1);
            assert_eq!(utf8_text, format!(" {label} "));
            assert_eq!(
                display_width_plain(&utf8_text),
                usize::from(soft_pill_width(label, true, utf8_icons))
            );
            assert_eq!(display_width_plain(&utf8_text), expected_base + 2);

            let nf_uncapped = soft_pill_spans(label, Color::White, Color::DarkGray, false, false, nf_icons);
            let nf_uncapped_text = spans_plain_text(&nf_uncapped);
            assert_eq!(nf_uncapped.len(), 1);
            assert_eq!(
                display_width_plain(&nf_uncapped_text),
                usize::from(soft_pill_width(label, false, nf_icons))
            );
            assert_eq!(display_width_plain(&nf_uncapped_text), expected_base + 2);

            let nf_capped = soft_pill_spans(label, Color::Black, Color::Cyan, true, true, nf_icons);
            let nf_capped_text = spans_plain_text(&nf_capped);
            assert_eq!(nf_capped.len(), 3);
            assert_eq!(nf_capped[0].content.as_ref(), "\u{e0b6}");
            assert_eq!(nf_capped[0].style.fg, Some(Color::Cyan));
            assert_eq!(nf_capped[1].content.as_ref(), format!(" {label} "));
            assert_eq!(nf_capped[1].style.fg, Some(Color::Black));
            assert_eq!(nf_capped[1].style.bg, Some(Color::Cyan));
            assert!(nf_capped[1].style.add_modifier.contains(Modifier::BOLD));
            assert_eq!(nf_capped[2].content.as_ref(), "\u{e0b4}");
            assert_eq!(nf_capped[2].style.fg, Some(Color::Cyan));
            assert_eq!(
                display_width_plain(&nf_capped_text),
                usize::from(soft_pill_width(label, true, nf_icons))
            );
            assert_eq!(display_width_plain(&nf_capped_text), expected_base + 4);
        }
    }

    #[test]
    fn action_pill_and_semantic_controls_render_expected_glyphs_and_colors() {
        let utf8 = TuiIcons::for_nerd_font(false);
        let nf = TuiIcons::for_nerd_font(true);

        let action = action_pill_span("Apply", Color::Green, true);
        assert_eq!(action.content.as_ref(), "( Apply )");
        assert_eq!(action.style.fg, Some(Color::Green));
        assert!(action.style.add_modifier.contains(Modifier::BOLD));

        let sw_on_utf8 = semantic_switch_spans(true, "On", "Off", utf8);
        assert_eq!(spans_plain_text(&sw_on_utf8), "(─●) On");
        assert_eq!(sw_on_utf8[0].style.fg, Some(Color::Green));
        assert!(sw_on_utf8[0].style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(sw_on_utf8[2].style.fg, Some(Color::Green));

        let sw_off_utf8 = semantic_switch_spans(false, "On", "Off", utf8);
        assert_eq!(spans_plain_text(&sw_off_utf8), "(○─) Off");
        assert_eq!(sw_off_utf8[0].style.fg, Some(Color::DarkGray));
        assert!(sw_off_utf8[0].style.add_modifier.contains(Modifier::DIM));
        assert_eq!(sw_off_utf8[2].style.fg, Some(Color::DarkGray));

        let sw_on_nf = semantic_switch_spans(true, "On", "Off", nf);
        assert_eq!(spans_plain_text(&sw_on_nf), "\u{f205} On");
        assert_eq!(sw_on_nf[0].style.fg, Some(Color::Green));

        let sw_off_nf = semantic_switch_spans(false, "On", "Off", nf);
        assert_eq!(spans_plain_text(&sw_off_nf), "\u{f204} Off");
        assert_eq!(sw_off_nf[0].style.fg, Some(Color::DarkGray));

        let chk_on = semantic_check_circle_span(true, utf8);
        assert_eq!(chk_on.content.as_ref(), "◉");
        assert_eq!(chk_on.style.fg, Some(Color::Green));
        assert!(chk_on.style.add_modifier.contains(Modifier::BOLD));

        let chk_off = semantic_check_circle_span(false, utf8);
        assert_eq!(chk_off.content.as_ref(), "○");
        assert_eq!(chk_off.style.fg, Some(Color::DarkGray));

        let chk_on_nf = semantic_check_circle_span(true, nf);
        assert_eq!(chk_on_nf.content.as_ref(), "\u{f058}");
        assert_eq!(chk_on_nf.style.fg, Some(Color::Green));

        let chk_off_nf = semantic_check_circle_span(false, nf);
        assert_eq!(chk_off_nf.content.as_ref(), "\u{f10c}");
        assert_eq!(chk_off_nf.style.fg, Some(Color::DarkGray));

        let tri_none = semantic_tri_bool_span(None, utf8);
        assert_eq!(tri_none.content.as_ref(), "◐ Inherit");
        assert_eq!(tri_none.style.fg, Some(Color::Gray));

        let tri_true = semantic_tri_bool_span(Some(true), nf);
        assert_eq!(tri_true.content.as_ref(), "● On");
        assert_eq!(tri_true.style.fg, Some(Color::Green));
        assert!(tri_true.style.add_modifier.contains(Modifier::BOLD));

        let tri_false = semantic_tri_bool_span(Some(false), utf8);
        assert_eq!(tri_false.content.as_ref(), "○ Off");
        assert_eq!(tri_false.style.fg, Some(Color::DarkGray));
    }

    #[test]
    fn section_divider_line_and_stepper_text_respect_exact_widths() {
        let div = section_divider_line("Colors", 16);
        let text = line_plain_text(&div);
        assert_eq!(text, "── Colors ──────");
        assert_eq!(display_width_plain(&text), 16);

        for width in [0, 1, 3, 6, 9, 10, 24] {
            let line = section_divider_line("Colors", width);
            assert_eq!(display_width_plain(&line_plain_text(&line)), width);
        }

        assert_eq!(line_plain_text(&section_divider_line("", 5)), "─────");
        assert_eq!(stepper_text("Working"), "‹ Working ›");
    }
}
