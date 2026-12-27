//! Shared UTF-8 "Option A Full Rounded + Soft Pills" TUI design-system primitives.
//!
//! This module implements the normative visual-chrome primitives for the interactive workbench
//! TUI (authoritative spec: `openspec/specs/tui-rounded-design-system/spec.md`; full visual guide:
//! `docs/tui-ux-guidelines.md`), superseding legacy square-bracket (`[Label]`) phrasing retained
//! as historical record in earlier specifications.
//!
//! # Core Design-System Principles
//!
//! - **Rounded containers:** Every frame uses `BorderType::Rounded` (`╭─╮╰─╯`) with zero
//!   square-bracket chrome.
//! - **Tight pills & `cap_bg` blending:** Solid pills render `<U+E0B6><label><U+E0B4>` (zero inner
//!   spaces) when Nerd Font is enabled and `" <label> "` when disabled, always measuring
//!   `display_width_plain(label) + 2`. Pills nested inside highlighted rows pass `cap_bg` so both
//!   caps blend seamlessly into the row background.
//! - **Selected action pill slots:** Focused buttons drop `( )` and render as tight bold
//!   rounded-capped solid accent pills, using fixed `label + 4` slots in horizontal modal rows
//!   (zero horizontal shift) and compact `label + 2` slots in list action rows; unselected buttons
//!   remain `( <label> )`.
//! - **Right-capped selected rows:** Active list rows fill `0..(width - 1)` with `Color::DarkGray`,
//!   apply [`lift_selected_row_contrast`] (lifting `Color::DarkGray` foregrounds to `Color::Gray`
//!   and stripping `Modifier::DIM`), preserve explicit nested backgrounds, and place `U+E0B4`
//!   (`bg = Color::Reset`) at column `width - 1` when Nerd Font is enabled.
//! - **Split-edge zero-jitter form rows:** Labels align flush-left (single trailing `:` stripped)
//!   and controls align flush-right against a constant right edge (`width - 1` when Nerd Font is
//!   enabled, else `width`). Unselected gaps `>= 3` draw dimmed `·` leaders; selected rows use
//!   spaces.
//! - **Semantic boolean & tri-state controls:** Binary switches (`(─●) On`/`(○─) Off` or Nerd Font
//!   `U+F205`/`U+F204`), multi-select check-circles (`◉`/`○` or `U+F058`/`U+F10C`), and tri-state
//!   overrides (`◐ Inherit`, `● On`, `○ Off`) convey state with distinct glyphs and color coding.
//! - **Nerd Font Off PUA-free parity:** With `icons.enabled == false`, every primitive emits zero
//!   BMP Private Use Area (`U+E000..=U+F8FF`) codepoints while preserving layout and hit-rect
//!   widths via [`TuiIcons`].
//!
//! # Public Primitive Inventory (16)
//!
//! - **Rounded containers:** [`rounded_block`], [`rounded_block_plain`]
//! - **Soft pills & width parity:** [`soft_pill_spans_on_bg`], [`soft_pill_spans`],
//!   [`soft_pill_width`]
//! - **Action buttons & slots:** [`selected_action_pill_spans`], [`action_button_slot_spans`],
//!   [`action_pill_span`]
//! - **Semantic boolean & tri-state controls:** [`semantic_switch_spans`],
//!   [`semantic_check_circle_span`], [`semantic_tri_bool_span`]
//! - **Selected-row highlighting & contrast:** [`lift_selected_row_contrast`],
//!   [`selected_row_line`]
//! - **Split-edge forms, dividers & steppers:** [`split_form_row_line`], [`section_divider_line`],
//!   [`stepper_text`]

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

/// Builds a soft pill (`" <label> "` when Nerd Font is disabled or uncapped, or tight
/// `<U+E0B6><label><U+E0B4>` with zero inner spaces when `capped_if_nerd && icons.enabled`).
///
/// When nested inside a highlighted row (such as `Color::DarkGray`), pass `cap_bg: Some(bg)` so
/// both rounded cap spans blend seamlessly with the row background instead of leaving notches.
///
/// The returned spans always have total terminal cell width equal to
/// [`soft_pill_width(label, capped_if_nerd, icons)`].
#[must_use]
pub fn soft_pill_spans_on_bg(
    label: &str,
    fg: Color,
    bg: Color,
    bold: bool,
    capped_if_nerd: bool,
    cap_bg: Option<Color>,
    icons: TuiIcons,
) -> Vec<Span<'static>> {
    let mut body_style = Style::default().fg(fg).bg(bg);
    if bold {
        body_style = body_style.add_modifier(Modifier::BOLD);
    }

    if capped_if_nerd && icons.enabled {
        let mut cap_style = Style::default().fg(bg);
        if let Some(cbg) = cap_bg {
            cap_style = cap_style.bg(cbg);
        }
        vec![
            Span::styled(icons.pill_left, cap_style),
            Span::styled(label.to_owned(), body_style),
            Span::styled(icons.pill_right, cap_style),
        ]
    } else {
        vec![Span::styled(format!(" {label} "), body_style)]
    }
}

/// Builds a soft pill delegating to [`soft_pill_spans_on_bg`] with `cap_bg: None`.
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
    soft_pill_spans_on_bg(label, fg, bg, bold, capped_if_nerd, None, icons)
}

/// Computes the exact terminal cell width produced by [`soft_pill_spans`] and
/// [`soft_pill_spans_on_bg`] (`display_width_plain(label) + 2`) so mouse hit rects remain aligned
/// identically across Nerd Font ON and OFF modes.
#[must_use]
pub fn soft_pill_width(label: &str, _capped_if_nerd: bool, _icons: TuiIcons) -> u16 {
    u16::try_from(display_width_plain(label).saturating_add(2)).unwrap_or(u16::MAX)
}

/// Renders a selected action button as a tight bold rounded-capped solid accent pill (dropping
/// `( )`). Delegates to [`soft_pill_spans_on_bg`] with `bold = true, capped_if_nerd = true`.
#[must_use]
pub fn selected_action_pill_spans(
    label: &str,
    fg: Color,
    bg: Color,
    cap_bg: Option<Color>,
    icons: TuiIcons,
) -> Vec<Span<'static>> {
    soft_pill_spans_on_bg(label, fg, bg, true, true, cap_bg, icons)
}

/// Renders an action button in either its unselected `( <label> )` form or its focused/selected
/// tight rounded-capped solid accent pill form.
///
/// When `fixed_slot` is `true` (horizontal modal button rows), a selected button is padded with
/// 1 space on each side (using `cap_bg` when provided) so its width remains `label_w + 4`,
/// matching unselected `( <label> )` with zero horizontal shift. When `fixed_slot` is `false`
/// (list action rows), a selected button uses the compact `label_w + 2` pill width.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn action_button_slot_spans(
    label: &str,
    selected: bool,
    fg: Color,
    unselected_bold: bool,
    selected_fg: Color,
    selected_bg: Color,
    cap_bg: Option<Color>,
    fixed_slot: bool,
    icons: TuiIcons,
) -> Vec<Span<'static>> {
    if !selected {
        return vec![action_pill_span(label, fg, unselected_bold)];
    }
    let pill = selected_action_pill_spans(label, selected_fg, selected_bg, cap_bg, icons);
    if !fixed_slot {
        return pill;
    }
    let pad_style = cap_bg.map_or_else(Style::default, |c| Style::default().bg(c));
    let mut out = Vec::with_capacity(pill.len() + 2);
    out.push(Span::styled(" ", pad_style));
    out.extend(pill);
    out.push(Span::styled(" ", pad_style));
    out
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
/// `(○─) Off` / `\u{f204} Off` in legible muted gray without `DIM` so OFF states remain visible
/// on dark terminal themes and selected rows).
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
        let style = Style::default().fg(Color::Gray);
        vec![
            Span::styled(icons.toggle_switch(false), style),
            Span::raw(" "),
            Span::styled(off_label.to_owned(), style),
        ]
    }
}

/// Renders a color-coded multi-select check-circle (`◉`/`\u{f058}` green+bold vs
/// `○`/`\u{f10c}` muted gray).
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
        Span::styled(icons.checkbox(false), Style::default().fg(Color::Gray))
    }
}

/// Renders a tri-state boolean indicator (`◐ Inherit` in gray, `● On` in green+bold, or
/// `○ Off` in legible muted gray).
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
        Some(false) => Span::styled("\u{25cb} Off", Style::default().fg(Color::Gray)),
    }
}

/// Lifts `Color::DarkGray` foreground spans and strips `Modifier::DIM` on rows highlighted with a
/// `Color::DarkGray` selection background so muted labels never become invisible on selection.
pub fn lift_selected_row_contrast(line: &mut Line<'_>) {
    for span in &mut line.spans {
        if span.style.fg == Some(Color::DarkGray) {
            span.style = span.style.fg(Color::Gray).remove_modifier(Modifier::DIM);
        } else if span.style.add_modifier.contains(Modifier::DIM) {
            span.style = span.style.remove_modifier(Modifier::DIM);
        }
    }
}

fn spans_display_width(spans: &[Span<'_>]) -> usize {
    spans
        .iter()
        .map(|s| display_width_plain(s.content.as_ref()))
        .sum()
}

fn clip_spans_to_width(spans: Vec<Span<'static>>, max_width: usize) -> (Vec<Span<'static>>, usize) {
    if max_width == 0 {
        return (Vec::new(), 0);
    }
    let mut out = Vec::with_capacity(spans.len());
    let mut used = 0usize;
    for span in spans {
        let remaining = max_width.saturating_sub(used);
        if remaining == 0 {
            break;
        }
        let w = display_width_plain(span.content.as_ref());
        if w <= remaining {
            out.push(span);
            used += w;
        } else {
            let clipped = truncate_to_width(span.content.as_ref(), remaining);
            if clipped.width > 0 {
                out.push(Span::styled(clipped.text, span.style));
                used += clipped.width;
            }
            break;
        }
    }
    (out, used)
}

/// Highlights a selected row with `Color::DarkGray` and a right-hand Nerd Font rounded cap
/// (`\u{e0b4}`) at column `width - 1` when `icons.enabled && width >= 2`.
///
/// Runs [`lift_selected_row_contrast`], sets `bg(Color::DarkGray)` only on spans whose background
/// is `None` or `Some(Color::Reset)` (preserving explicit nested backgrounds such as color chips
/// or capped pills), clips overflowing spans by terminal column width, and falls back cleanly to
/// full-width `Color::DarkGray` when Nerd Font is disabled or `width <= 1`.
#[must_use]
pub fn selected_row_line(mut line: Line<'static>, width: u16, icons: TuiIcons) -> Line<'static> {
    if width == 0 {
        return Line::default();
    }
    lift_selected_row_contrast(&mut line);
    for span in &mut line.spans {
        if matches!(span.style.bg, None | Some(Color::Reset)) {
            span.style = span.style.bg(Color::DarkGray);
        }
    }
    let use_cap = icons.enabled && width >= 2;
    let content_w = if use_cap {
        usize::from(width - 1)
    } else {
        usize::from(width)
    };
    let (mut spans, used_w) = clip_spans_to_width(line.spans, content_w);
    let pad = content_w.saturating_sub(used_w);
    if pad > 0 {
        spans.push(Span::styled(
            " ".repeat(pad),
            Style::default().bg(Color::DarkGray),
        ));
    }
    if use_cap {
        spans.push(Span::styled(
            icons.pill_right,
            Style::default().fg(Color::DarkGray).bg(Color::Reset),
        ));
    }
    Line::from(spans)
}

/// Builds a split-edge form row with `prefix` + `label` (stripping a single trailing `:`)
/// flush-left and `control_spans` flush-right against a consistent right edge (`width - 1` under
/// Nerd Font ON when `width >= 2`, else `width`) so controls never shift horizontally when
/// selection changes.
///
/// Unselected rows draw dimmed `·` leaders whenever `gap >= 3`; selected rows (and narrow gaps)
/// use spaces. Returns `(line, control_start_col)`.
#[must_use]
pub fn split_form_row_line(
    prefix: &str,
    label: &str,
    label_style: Style,
    control_spans: Vec<Span<'static>>,
    width: u16,
    selected: bool,
    icons: TuiIcons,
) -> (Line<'static>, u16) {
    let content_w = if icons.enabled && width >= 2 {
        usize::from(width - 1)
    } else {
        usize::from(width)
    };
    if content_w == 0 {
        return (Line::default(), 0);
    }

    let clean_label = label.strip_suffix(':').unwrap_or(label);
    let control_w = spans_display_width(&control_spans);
    if control_w >= content_w {
        let (clipped, _) = clip_spans_to_width(control_spans, content_w);
        return (Line::from(clipped), 0);
    }

    let control_start = content_w - control_w;
    let max_left = if control_w > 0 {
        control_start.saturating_sub(1)
    } else {
        content_w
    };

    let prefix_w = display_width_plain(prefix);
    let label_w = display_width_plain(clean_label);
    let mut spans = Vec::new();
    let left_w = if prefix_w >= max_left {
        let clipped_prefix = truncate_to_width(prefix, max_left);
        if clipped_prefix.width > 0 {
            spans.push(Span::styled(clipped_prefix.text, label_style));
        }
        clipped_prefix.width
    } else {
        if !prefix.is_empty() {
            spans.push(Span::styled(prefix.to_owned(), label_style));
        }
        let label_budget = max_left - prefix_w;
        if label_w <= label_budget {
            if !clean_label.is_empty() {
                spans.push(Span::styled(clean_label.to_owned(), label_style));
            }
            prefix_w + label_w
        } else {
            let clipped_label = truncate_to_width(clean_label, label_budget);
            if clipped_label.width > 0 {
                spans.push(Span::styled(clipped_label.text, label_style));
            }
            prefix_w + clipped_label.width
        }
    };

    let gap = control_start.saturating_sub(left_w);
    if !selected && gap >= 3 {
        let leader_style = Style::default()
            .fg(Color::DarkGray)
            .add_modifier(Modifier::DIM);
        spans.push(Span::raw(" "));
        spans.push(Span::styled("\u{00b7}".repeat(gap - 2), leader_style));
        spans.push(Span::raw(" "));
    } else if gap > 0 {
        spans.push(Span::raw(" ".repeat(gap)));
    }

    spans.extend(control_spans);
    (
        Line::from(spans),
        u16::try_from(control_start).unwrap_or(u16::MAX),
    )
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

            let utf8_capped =
                soft_pill_spans(label, Color::Black, Color::Cyan, true, true, utf8_icons);
            let utf8_text = spans_plain_text(&utf8_capped);
            assert_eq!(utf8_capped.len(), 1);
            assert_eq!(utf8_text, format!(" {label} "));
            assert!(
                !utf8_text
                    .chars()
                    .any(|c| ('\u{e000}'..='\u{f8ff}').contains(&c))
            );
            assert_eq!(
                display_width_plain(&utf8_text),
                usize::from(soft_pill_width(label, true, utf8_icons))
            );
            assert_eq!(display_width_plain(&utf8_text), expected_base + 2);

            let nf_uncapped =
                soft_pill_spans(label, Color::White, Color::DarkGray, false, false, nf_icons);
            let nf_uncapped_text = spans_plain_text(&nf_uncapped);
            assert_eq!(nf_uncapped.len(), 1);
            assert_eq!(nf_uncapped_text, format!(" {label} "));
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
            assert_eq!(nf_capped[0].style.bg, None);
            assert_eq!(nf_capped[1].content.as_ref(), label);
            assert_eq!(nf_capped[1].style.fg, Some(Color::Black));
            assert_eq!(nf_capped[1].style.bg, Some(Color::Cyan));
            assert!(nf_capped[1].style.add_modifier.contains(Modifier::BOLD));
            assert_eq!(nf_capped[2].content.as_ref(), "\u{e0b4}");
            assert_eq!(nf_capped[2].style.fg, Some(Color::Cyan));
            assert_eq!(nf_capped[2].style.bg, None);
            assert_eq!(
                display_width_plain(&nf_capped_text),
                usize::from(soft_pill_width(label, true, nf_icons))
            );
            assert_eq!(display_width_plain(&nf_capped_text), expected_base + 2);
            assert_eq!(
                soft_pill_width(label, true, nf_icons),
                soft_pill_width(label, true, utf8_icons)
            );

            let nested = soft_pill_spans_on_bg(
                label,
                Color::Black,
                Color::Green,
                true,
                true,
                Some(Color::DarkGray),
                nf_icons,
            );
            assert_eq!(nested.len(), 3);
            assert_eq!(nested[0].content.as_ref(), "\u{e0b6}");
            assert_eq!(nested[0].style.fg, Some(Color::Green));
            assert_eq!(nested[0].style.bg, Some(Color::DarkGray));
            assert_eq!(nested[1].content.as_ref(), label);
            assert_eq!(nested[1].style.fg, Some(Color::Black));
            assert_eq!(nested[1].style.bg, Some(Color::Green));
            assert_eq!(nested[2].content.as_ref(), "\u{e0b4}");
            assert_eq!(nested[2].style.fg, Some(Color::Green));
            assert_eq!(nested[2].style.bg, Some(Color::DarkGray));
            assert_eq!(
                display_width_plain(&spans_plain_text(&nested)),
                expected_base + 2
            );

            let nested_utf8 = soft_pill_spans_on_bg(
                label,
                Color::Black,
                Color::Green,
                false,
                true,
                Some(Color::DarkGray),
                utf8_icons,
            );
            assert_eq!(spans_plain_text(&nested_utf8), format!(" {label} "));
            assert_eq!(nested_utf8[0].style.bg, Some(Color::Green));
            assert!(!nested_utf8[0].style.add_modifier.contains(Modifier::BOLD));
        }
    }

    #[test]
    fn selected_action_pill_and_button_slots_preserve_expected_widths_and_cap_bg() {
        let utf8 = TuiIcons::for_nerd_font(false);
        let nf = TuiIcons::for_nerd_font(true);
        let label = "Save & Quit";
        let label_w = display_width_plain(label);

        let standalone_nf = selected_action_pill_spans(label, Color::Black, Color::Green, None, nf);
        assert_eq!(
            spans_plain_text(&standalone_nf),
            format!("\u{e0b6}{label}\u{e0b4}")
        );
        assert_eq!(standalone_nf[0].style.fg, Some(Color::Green));
        assert_eq!(standalone_nf[0].style.bg, None);
        assert!(standalone_nf[1].style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(
            display_width_plain(&spans_plain_text(&standalone_nf)),
            label_w + 2
        );

        let standalone_utf8 = selected_action_pill_spans(
            label,
            Color::Black,
            Color::Green,
            Some(Color::DarkGray),
            utf8,
        );
        assert_eq!(spans_plain_text(&standalone_utf8), format!(" {label} "));
        assert!(
            !spans_plain_text(&standalone_utf8)
                .chars()
                .any(|c| ('\u{e000}'..='\u{f8ff}').contains(&c))
        );
        assert_eq!(
            display_width_plain(&spans_plain_text(&standalone_utf8)),
            label_w + 2
        );

        // Unselected buttons stay `( <label> )` respecting `unselected_bold`.
        let unsel_bold = action_button_slot_spans(
            label,
            false,
            Color::Green,
            true,
            Color::Black,
            Color::Green,
            None,
            true,
            nf,
        );
        assert_eq!(unsel_bold.len(), 1);
        assert_eq!(unsel_bold[0].content.as_ref(), format!("( {label} )"));
        assert_eq!(unsel_bold[0].style.fg, Some(Color::Green));
        assert!(unsel_bold[0].style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(
            display_width_plain(&spans_plain_text(&unsel_bold)),
            label_w + 4
        );

        let unsel_plain = action_button_slot_spans(
            label,
            false,
            Color::Gray,
            false,
            Color::Black,
            Color::Yellow,
            None,
            false,
            utf8,
        );
        assert_eq!(unsel_plain[0].content.as_ref(), format!("( {label} )"));
        assert!(!unsel_plain[0].style.add_modifier.contains(Modifier::BOLD));

        // Fixed modal slot keeps `label_w + 4` across Nerd Font ON/OFF and applies `cap_bg` to pads.
        let fixed_nf = action_button_slot_spans(
            label,
            true,
            Color::Green,
            false,
            Color::Black,
            Color::Green,
            Some(Color::DarkGray),
            true,
            nf,
        );
        assert_eq!(
            spans_plain_text(&fixed_nf),
            format!(" \u{e0b6}{label}\u{e0b4} ")
        );
        assert_eq!(
            display_width_plain(&spans_plain_text(&fixed_nf)),
            label_w + 4
        );
        assert_eq!(fixed_nf[0].style.bg, Some(Color::DarkGray));
        assert_eq!(fixed_nf[1].style.bg, Some(Color::DarkGray));
        assert_eq!(fixed_nf[3].style.bg, Some(Color::DarkGray));
        assert_eq!(fixed_nf[4].style.bg, Some(Color::DarkGray));

        let fixed_utf8 = action_button_slot_spans(
            label,
            true,
            Color::Green,
            false,
            Color::Black,
            Color::Green,
            None,
            true,
            utf8,
        );
        assert_eq!(spans_plain_text(&fixed_utf8), format!("  {label}  "));
        assert_eq!(
            display_width_plain(&spans_plain_text(&fixed_utf8)),
            label_w + 4
        );
        assert_eq!(fixed_utf8[0].style.bg, None);
        assert_eq!(fixed_utf8[2].style.bg, None);

        // Compact list action slot uses `label_w + 2` with nested `cap_bg`.
        let compact_nf = action_button_slot_spans(
            label,
            true,
            Color::Cyan,
            true,
            Color::Black,
            Color::Cyan,
            Some(Color::DarkGray),
            false,
            nf,
        );
        assert_eq!(
            spans_plain_text(&compact_nf),
            format!("\u{e0b6}{label}\u{e0b4}")
        );
        assert_eq!(
            display_width_plain(&spans_plain_text(&compact_nf)),
            label_w + 2
        );
        assert_eq!(compact_nf[0].style.bg, Some(Color::DarkGray));
        assert_eq!(compact_nf[2].style.bg, Some(Color::DarkGray));
    }

    #[test]
    fn selected_row_line_lifts_contrast_preserves_nested_bg_clips_and_caps() {
        let utf8 = TuiIcons::for_nerd_font(false);
        let nf = TuiIcons::for_nerd_font(true);

        assert_eq!(selected_row_line(Line::from("abc"), 0, nf).spans.len(), 0);

        let build_sample = || {
            Line::from(vec![
                Span::styled(
                    "dim ",
                    Style::default()
                        .fg(Color::DarkGray)
                        .add_modifier(Modifier::DIM),
                ),
                Span::styled("chip", Style::default().fg(Color::Black).bg(Color::Cyan)),
                Span::styled(" rst", Style::default().fg(Color::White).bg(Color::Reset)),
            ])
        };

        // Short line pads to width - 1 and places U+E0B4 with bg = Reset under Nerd Font ON.
        let short_nf = selected_row_line(build_sample(), 18, nf);
        assert_eq!(display_width_plain(&line_plain_text(&short_nf)), 18);
        assert_eq!(short_nf.spans[0].style.fg, Some(Color::Gray));
        assert!(!short_nf.spans[0].style.add_modifier.contains(Modifier::DIM));
        assert_eq!(short_nf.spans[0].style.bg, Some(Color::DarkGray));
        assert_eq!(short_nf.spans[1].style.bg, Some(Color::Cyan));
        assert_eq!(short_nf.spans[2].style.bg, Some(Color::DarkGray));
        assert_eq!(short_nf.spans[3].content.as_ref(), "     ");
        assert_eq!(short_nf.spans[3].style.bg, Some(Color::DarkGray));
        let cap = short_nf.spans.last().expect("right cap");
        assert_eq!(cap.content.as_ref(), "\u{e0b4}");
        assert_eq!(cap.style.fg, Some(Color::DarkGray));
        assert_eq!(cap.style.bg, Some(Color::Reset));

        // Exact fit (content width == 12, total width == 13 with cap) adds no padding span.
        let exact_nf = selected_row_line(build_sample(), 13, nf);
        assert_eq!(display_width_plain(&line_plain_text(&exact_nf)), 13);
        assert_eq!(exact_nf.spans.len(), 4);
        assert_eq!(exact_nf.spans[3].content.as_ref(), "\u{e0b4}");

        // Overflowing line clips cleanly to width - 1 before appending cap.
        let overflow_nf = selected_row_line(build_sample(), 8, nf);
        assert_eq!(display_width_plain(&line_plain_text(&overflow_nf)), 8);
        assert_eq!(line_plain_text(&overflow_nf), "dim chi\u{e0b4}");
        assert_eq!(overflow_nf.spans[1].style.bg, Some(Color::Cyan));
        assert_eq!(
            overflow_nf.spans.last().unwrap().content.as_ref(),
            "\u{e0b4}"
        );

        // Nerd Font OFF fills full width with no PUA cap glyph.
        let short_utf8 = selected_row_line(build_sample(), 18, utf8);
        assert_eq!(display_width_plain(&line_plain_text(&short_utf8)), 18);
        assert!(
            !line_plain_text(&short_utf8)
                .chars()
                .any(|c| ('\u{e000}'..='\u{f8ff}').contains(&c))
        );
        assert_eq!(short_utf8.spans[0].style.fg, Some(Color::Gray));
        assert_eq!(short_utf8.spans[1].style.bg, Some(Color::Cyan));
        assert_eq!(short_utf8.spans[2].style.bg, Some(Color::DarkGray));
        assert_eq!(
            short_utf8.spans.last().unwrap().style.bg,
            Some(Color::DarkGray)
        );

        // width == 1 degrades gracefully under Nerd Font ON (no cap, full 1-col highlight).
        let one_col = selected_row_line(build_sample(), 1, nf);
        assert_eq!(display_width_plain(&line_plain_text(&one_col)), 1);
        assert_eq!(line_plain_text(&one_col), "d");
        assert_eq!(one_col.spans[0].style.bg, Some(Color::DarkGray));
    }

    #[test]
    fn split_form_row_line_aligns_edges_leaders_truncation_and_zero_jitter() {
        let utf8 = TuiIcons::for_nerd_font(false);
        let nf = TuiIcons::for_nerd_font(true);
        let label_style = Style::default().fg(Color::White);
        let ctrl = || vec![Span::styled("On", Style::default().fg(Color::Green))];

        // Zero horizontal jitter: control_start_col identical between unselected and selected.
        let (unsel_nf, unsel_col_nf) =
            split_form_row_line("  ", "Show Icon:", label_style, ctrl(), 24, false, nf);
        let (sel_nf, sel_col_nf) =
            split_form_row_line("▸ ", "Show Icon:", label_style, ctrl(), 24, true, nf);
        assert_eq!(unsel_col_nf, 21);
        assert_eq!(sel_col_nf, unsel_col_nf);
        assert_eq!(line_plain_text(&unsel_nf), "  Show Icon ········ On");
        assert_eq!(line_plain_text(&sel_nf), "▸ Show Icon          On");
        assert_eq!(display_width_plain(&line_plain_text(&unsel_nf)), 23);
        assert_eq!(display_width_plain(&line_plain_text(&sel_nf)), 23);
        // Trailing colon stripped; leader span is dimmed DarkGray.
        assert!(!line_plain_text(&unsel_nf).contains(':'));
        assert_eq!(unsel_nf.spans[3].style.fg, Some(Color::DarkGray));
        assert!(unsel_nf.spans[3].style.add_modifier.contains(Modifier::DIM));

        // Internal colons are preserved while a single trailing colon is stripped.
        let (colon_line, _) =
            split_form_row_line("", "hide: no_vcs:", label_style, ctrl(), 24, true, utf8);
        assert!(line_plain_text(&colon_line).starts_with("hide: no_vcs "));

        // Nerd Font OFF uses full `width` as right edge.
        let (unsel_utf8, col_utf8) =
            split_form_row_line("  ", "Show Icon:", label_style, ctrl(), 24, false, utf8);
        assert_eq!(col_utf8, 22);
        assert_eq!(display_width_plain(&line_plain_text(&unsel_utf8)), 24);
        assert_eq!(line_plain_text(&unsel_utf8), "  Show Icon ········· On");

        // Leader threshold: gap == 3 draws 1 dot; gap == 2 draws spaces.
        let (gap3, _) = split_form_row_line("", "Icon", label_style, ctrl(), 9, false, utf8);
        assert_eq!(line_plain_text(&gap3), "Icon · On");
        let (gap2, _) = split_form_row_line("", "Icon", label_style, ctrl(), 8, false, utf8);
        assert_eq!(line_plain_text(&gap2), "Icon  On");

        // Narrow row truncates label cleanly without overlapping control.
        let (narrow, narrow_col) = split_form_row_line(
            "▸ ",
            "Very Long Property Label:",
            label_style,
            ctrl(),
            12,
            false,
            nf,
        );
        assert_eq!(narrow_col, 9);
        assert_eq!(display_width_plain(&line_plain_text(&narrow)), 11);
        assert!(line_plain_text(&narrow).ends_with(" On"));

        // Prefix wider than budget clips prefix cleanly without panicking.
        let (tiny_prefix, tiny_col) =
            split_form_row_line("▸▸▸▸▸", "Label", label_style, ctrl(), 6, false, utf8);
        assert_eq!(tiny_col, 4);
        assert_eq!(display_width_plain(&line_plain_text(&tiny_prefix)), 6);
        assert!(line_plain_text(&tiny_prefix).ends_with(" On"));

        // Control wider than or equal to content_w clips control via truncate_to_width and returns offset 0.
        let (ctrl_overflow, ctrl_col) = split_form_row_line(
            "",
            "A",
            label_style,
            vec![Span::raw("1234567890")],
            6,
            false,
            nf,
        );
        assert_eq!(ctrl_col, 0);
        assert_eq!(line_plain_text(&ctrl_overflow), "12...");
        assert_eq!(display_width_plain(&line_plain_text(&ctrl_overflow)), 5);

        // Degenerate zero width.
        let (empty, empty_col) = split_form_row_line("", "A", label_style, ctrl(), 0, false, nf);
        assert_eq!(empty_col, 0);
        assert!(empty.spans.is_empty());

        // Selected split row composes cleanly with selected_row_line without padding shift.
        let framed = selected_row_line(sel_nf, 24, nf);
        assert_eq!(display_width_plain(&line_plain_text(&framed)), 24);
        assert_eq!(line_plain_text(&framed), "▸ Show Icon          On\u{e0b4}");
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
        assert_eq!(sw_off_utf8[0].style.fg, Some(Color::Gray));
        assert!(!sw_off_utf8[0].style.add_modifier.contains(Modifier::DIM));
        assert_eq!(sw_off_utf8[2].style.fg, Some(Color::Gray));

        let sw_on_nf = semantic_switch_spans(true, "On", "Off", nf);
        assert_eq!(spans_plain_text(&sw_on_nf), "\u{f205} On");
        assert_eq!(sw_on_nf[0].style.fg, Some(Color::Green));

        let sw_off_nf = semantic_switch_spans(false, "On", "Off", nf);
        assert_eq!(spans_plain_text(&sw_off_nf), "\u{f204} Off");
        assert_eq!(sw_off_nf[0].style.fg, Some(Color::Gray));
        assert!(!sw_off_nf[0].style.add_modifier.contains(Modifier::DIM));

        let chk_on = semantic_check_circle_span(true, utf8);
        assert_eq!(chk_on.content.as_ref(), "◉");
        assert_eq!(chk_on.style.fg, Some(Color::Green));
        assert!(chk_on.style.add_modifier.contains(Modifier::BOLD));

        let chk_off = semantic_check_circle_span(false, utf8);
        assert_eq!(chk_off.content.as_ref(), "○");
        assert_eq!(chk_off.style.fg, Some(Color::Gray));

        let chk_on_nf = semantic_check_circle_span(true, nf);
        assert_eq!(chk_on_nf.content.as_ref(), "\u{f058}");
        assert_eq!(chk_on_nf.style.fg, Some(Color::Green));

        let chk_off_nf = semantic_check_circle_span(false, nf);
        assert_eq!(chk_off_nf.content.as_ref(), "\u{f10c}");
        assert_eq!(chk_off_nf.style.fg, Some(Color::Gray));

        let tri_none = semantic_tri_bool_span(None, utf8);
        assert_eq!(tri_none.content.as_ref(), "◐ Inherit");
        assert_eq!(tri_none.style.fg, Some(Color::Gray));

        let tri_true = semantic_tri_bool_span(Some(true), nf);
        assert_eq!(tri_true.content.as_ref(), "● On");
        assert_eq!(tri_true.style.fg, Some(Color::Green));
        assert!(tri_true.style.add_modifier.contains(Modifier::BOLD));

        let tri_false = semantic_tri_bool_span(Some(false), utf8);
        assert_eq!(tri_false.content.as_ref(), "○ Off");
        assert_eq!(tri_false.style.fg, Some(Color::Gray));

        let mut selected_line = Line::from(vec![
            Span::styled(
                "muted",
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(Modifier::DIM),
            ),
            Span::styled("on", Style::default().fg(Color::Green)),
        ]);
        lift_selected_row_contrast(&mut selected_line);
        assert_eq!(selected_line.spans[0].style.fg, Some(Color::Gray));
        assert!(
            !selected_line.spans[0]
                .style
                .add_modifier
                .contains(Modifier::DIM)
        );
        assert_eq!(selected_line.spans[1].style.fg, Some(Color::Green));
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

    #[test]
    fn docs_stay_synced_with_public_tui_design_system_helpers() {
        const AGENTS_MD: &str = include_str!("../../AGENTS.md");
        const GUIDELINES_MD: &str = include_str!("../../docs/tui-ux-guidelines.md");

        let style_helpers = [
            "rounded_block",
            "rounded_block_plain",
            "soft_pill_spans_on_bg",
            "soft_pill_spans",
            "soft_pill_width",
            "selected_action_pill_spans",
            "action_button_slot_spans",
            "action_pill_span",
            "semantic_switch_spans",
            "semantic_check_circle_span",
            "semantic_tri_bool_span",
            "lift_selected_row_contrast",
            "selected_row_line",
            "split_form_row_line",
            "section_divider_line",
            "stepper_text",
        ];
        let icon_entrypoints = [
            "TuiIcons::for_nerd_font",
            "tab_icon",
            "tab_prefix",
            "settings_prefix",
            "checkbox",
            "toggle_switch",
            "row_prefix",
        ];

        for (doc_name, contents) in [
            ("AGENTS.md", AGENTS_MD),
            ("docs/tui-ux-guidelines.md", GUIDELINES_MD),
        ] {
            for helper in style_helpers.into_iter().chain(icon_entrypoints) {
                let token = format!("`{helper}`");
                assert!(
                    contents.contains(&token),
                    "{doc_name} is missing documented TUI design-system helper {token}"
                );
            }
        }
    }
}
