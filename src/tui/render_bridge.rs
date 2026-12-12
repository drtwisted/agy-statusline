//! Rendering bridge converting Wave 6 `StyledRun` / `RenderedLine` IR into Ratatui `Span` and `Line`.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use crate::config::{BasicColor, ColorSpec};
use crate::render::{
    RenderedLine, RenderedStatusLine, ResolvedColorLevel, StyledRun, downsample_color,
};

/// Maps a Wave 2 [`BasicColor`] to its canonical ANSI 16-color [`ratatui::style::Color`].
#[must_use]
pub const fn basic_color_to_ratatui(color: BasicColor) -> Color {
    match color {
        BasicColor::Black => Color::Black,
        BasicColor::Red => Color::Red,
        BasicColor::Green => Color::Green,
        BasicColor::Yellow => Color::Yellow,
        BasicColor::Blue => Color::Blue,
        BasicColor::Magenta => Color::Magenta,
        BasicColor::Cyan => Color::Cyan,
        BasicColor::White => Color::Gray,
        BasicColor::BrightBlack => Color::DarkGray,
        BasicColor::BrightRed => Color::LightRed,
        BasicColor::BrightGreen => Color::LightGreen,
        BasicColor::BrightYellow => Color::LightYellow,
        BasicColor::BrightBlue => Color::LightBlue,
        BasicColor::BrightMagenta => Color::LightMagenta,
        BasicColor::BrightCyan => Color::LightCyan,
        BasicColor::BrightWhite => Color::White,
    }
}

/// Converts a [`ColorSpec`] into a Ratatui [`Color`] after downsampling with Wave 6's
/// [`downsample_color`] for `level`.
///
/// Returns `None` when `level == ResolvedColorLevel::None`.
#[must_use]
pub fn color_spec_to_ratatui(spec: ColorSpec, level: ResolvedColorLevel) -> Option<Color> {
    let resolved = downsample_color(spec, level)?;
    Some(match resolved {
        ColorSpec::Basic(basic) => basic_color_to_ratatui(basic),
        ColorSpec::Ansi256(index) => Color::Indexed(index),
        ColorSpec::Rgb { r, g, b } => Color::Rgb(r, g, b),
    })
}

/// Converts a Wave 6 [`StyledRun`] into an owned Ratatui [`Span<'static>`] honoring `level`,
/// `bold`, and `dim` attributes.
#[must_use]
pub fn styled_run_to_span(run: &StyledRun, level: ResolvedColorLevel) -> Span<'static> {
    let mut style = Style::default();
    if let Some(fg) = run.fg.and_then(|c| color_spec_to_ratatui(c, level)) {
        style = style.fg(fg);
    }
    if let Some(bg) = run.bg.and_then(|c| color_spec_to_ratatui(c, level)) {
        style = style.bg(bg);
    }
    if run.bold {
        style = style.add_modifier(Modifier::BOLD);
    }
    if run.dim {
        style = style.add_modifier(Modifier::DIM);
    }
    Span::styled(run.text.clone(), style)
}

/// Converts a single [`RenderedLine`] into a Ratatui [`Line<'static>`], preserving exact span
/// ordering and escape-free plain text.
#[must_use]
pub fn rendered_line_to_ratatui_line(
    line: &RenderedLine,
    level: ResolvedColorLevel,
) -> Line<'static> {
    let spans: Vec<Span<'static>> = line
        .styled_runs
        .iter()
        .map(|run| styled_run_to_span(run, level))
        .collect();
    Line::from(spans)
}

/// Converts a multi-line [`RenderedStatusLine`] into ordered Ratatui [`Line<'static>`] rows.
#[must_use]
pub fn rendered_status_line_to_ratatui_lines(
    status: &RenderedStatusLine,
    level: ResolvedColorLevel,
) -> Vec<Line<'static>> {
    status
        .lines
        .iter()
        .map(|line| rendered_line_to_ratatui_line(line, level))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::render::{RenderEngine, RenderOptions, ResolvedStyle};
    use crate::widgets::MockScenario;

    #[test]
    fn basic16_ansi256_rgb_and_modifiers_map_faithfully_across_color_levels() {
        let mut line = RenderedLine::empty(0);
        line.styled_runs = vec![
            StyledRun::from_style(
                "basic ",
                ResolvedStyle {
                    fg: Some(ColorSpec::Basic(BasicColor::White)),
                    bg: Some(ColorSpec::Basic(BasicColor::BrightBlack)),
                    bold: true,
                    dim: false,
                },
                None,
                Some(0),
            ),
            StyledRun::from_style(
                "idx ",
                ResolvedStyle {
                    fg: Some(ColorSpec::Ansi256(196)),
                    bg: Some(ColorSpec::Basic(BasicColor::BrightWhite)),
                    bold: false,
                    dim: true,
                },
                None,
                Some(1),
            ),
            StyledRun::from_style(
                "rgb",
                ResolvedStyle {
                    fg: Some(ColorSpec::Rgb {
                        r: 255,
                        g: 128,
                        b: 0,
                    }),
                    bg: Some(ColorSpec::Rgb {
                        r: 10,
                        g: 20,
                        b: 30,
                    }),
                    bold: true,
                    dim: true,
                },
                None,
                Some(2),
            ),
        ];
        line.finalize(ResolvedColorLevel::Truecolor);

        // Truecolor: preserves Basic, Indexed, and Rgb directly.
        let tc = rendered_line_to_ratatui_line(&line, ResolvedColorLevel::Truecolor);
        assert_eq!(tc.spans.len(), 3);
        assert_eq!(tc.spans[0].content, "basic ");
        assert_eq!(tc.spans[0].style.fg, Some(Color::Gray));
        assert_eq!(tc.spans[0].style.bg, Some(Color::DarkGray));
        assert!(tc.spans[0].style.add_modifier.contains(Modifier::BOLD));
        assert!(!tc.spans[0].style.add_modifier.contains(Modifier::DIM));

        assert_eq!(tc.spans[1].content, "idx ");
        assert_eq!(tc.spans[1].style.fg, Some(Color::Indexed(196)));
        assert_eq!(tc.spans[1].style.bg, Some(Color::White));
        assert!(tc.spans[1].style.add_modifier.contains(Modifier::DIM));

        assert_eq!(tc.spans[2].content, "rgb");
        assert_eq!(tc.spans[2].style.fg, Some(Color::Rgb(255, 128, 0)));
        assert_eq!(tc.spans[2].style.bg, Some(Color::Rgb(10, 20, 30)));
        assert!(
            tc.spans[2]
                .style
                .add_modifier
                .contains(Modifier::BOLD | Modifier::DIM)
        );

        // Ansi256: RGB downsamples to Indexed(..), Basic & Indexed remain intact.
        let a256 = rendered_line_to_ratatui_line(&line, ResolvedColorLevel::Ansi256);
        assert_eq!(a256.spans[0].style.fg, Some(Color::Gray));
        assert_eq!(a256.spans[1].style.fg, Some(Color::Indexed(196)));
        assert!(matches!(a256.spans[2].style.fg, Some(Color::Indexed(_))));
        assert!(matches!(a256.spans[2].style.bg, Some(Color::Indexed(_))));

        // Basic16: Indexed and RGB downsample to Basic 16 Ratatui Colors.
        let b16 = rendered_line_to_ratatui_line(&line, ResolvedColorLevel::Basic16);
        assert_eq!(b16.spans[0].style.fg, Some(Color::Gray));
        assert!(!matches!(
            b16.spans[1].style.fg,
            None | Some(Color::Indexed(_) | Color::Rgb(_, _, _))
        ));
        assert!(!matches!(
            b16.spans[2].style.fg,
            None | Some(Color::Indexed(_) | Color::Rgb(_, _, _))
        ));
        assert!(
            b16.spans[2]
                .style
                .add_modifier
                .contains(Modifier::BOLD | Modifier::DIM)
        );

        // None: fg/bg suppressed while text and bold/dim modifiers remain intact.
        let none = rendered_line_to_ratatui_line(&line, ResolvedColorLevel::None);
        for (idx, span) in none.spans.iter().enumerate() {
            assert_eq!(span.style.fg, None);
            assert_eq!(span.style.bg, None);
            assert_eq!(span.content, line.styled_runs[idx].text);
        }
        assert!(none.spans[0].style.add_modifier.contains(Modifier::BOLD));
        assert!(none.spans[1].style.add_modifier.contains(Modifier::DIM));
        assert!(
            none.spans[2]
                .style
                .add_modifier
                .contains(Modifier::BOLD | Modifier::DIM)
        );
    }

    #[test]
    fn multi_line_status_line_bridge_matches_plain_text_without_ansi_escapes() {
        let engine = RenderEngine::with_builtins();
        let mut cfg = Config::default();
        cfg.lines.push(cfg.lines[0].clone());
        let ctx = MockScenario::Working.build_context();
        let opts = RenderOptions::default().with_terminal_width(120);

        let rendered = engine.render_status_line(&cfg, &ctx, &opts);
        let bridged =
            rendered_status_line_to_ratatui_lines(&rendered, ResolvedColorLevel::Truecolor);

        assert_eq!(bridged.len(), rendered.lines.len());
        for (ratatui_line, rendered_line) in bridged.iter().zip(&rendered.lines) {
            let joined: String = ratatui_line
                .spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect();
            assert_eq!(joined, rendered_line.plain);
            assert!(!joined.contains('\x1b'));
        }
    }
}
