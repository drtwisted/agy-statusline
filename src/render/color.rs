//! Terminal color capability detection, lossless downsampling, and SGR / OSC 8 serialization.

use std::fmt::Write as _;

use crate::config::{BasicColor, ColorLevel, ColorSpec};
use crate::widgets::format::sanitize_hyperlink_url;

/// ANSI SGR reset sequence closing active foreground, background, and text attributes.
pub const ANSI_RESET: &str = "\x1b[0m";

/// ST-terminated OSC 8 hyperlink closing sequence.
pub const OSC8_CLOSE: &str = "\x1b]8;;\x1b\\";

/// Concrete terminal color capability level after resolving [`ColorLevel::Auto`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ResolvedColorLevel {
    /// Suppress all ANSI SGR sequences.
    None,
    /// Restrict colors to the standard 16 ANSI palette.
    Basic16,
    /// Restrict colors to Basic 16 + xterm 256-color palette (`38;5;n` / `48;5;n`).
    Ansi256,
    /// Emit 24-bit RGB truecolor sequences (`38;2;r;g;b` / `48;2;r;g;b`).
    Truecolor,
}

/// Pure environment snapshot used by [`resolve_color_level`] for deterministic capability detection.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ColorEnv {
    /// Value of `NO_COLOR`, if set.
    pub no_color: Option<String>,
    /// Value of `COLORTERM`, if set.
    pub colorterm: Option<String>,
    /// Value of `TERM`, if set.
    pub term: Option<String>,
}

impl ColorEnv {
    /// Reads `NO_COLOR`, `COLORTERM`, and `TERM` from the current process environment.
    #[must_use]
    pub fn from_env() -> Self {
        Self {
            no_color: std::env::var("NO_COLOR").ok(),
            colorterm: std::env::var("COLORTERM").ok(),
            term: std::env::var("TERM").ok(),
        }
    }
}

/// Resolves `requested` against a supplied [`ColorEnv`] without reading global process state.
#[must_use]
pub fn resolve_color_level(requested: ColorLevel, env: &ColorEnv) -> ResolvedColorLevel {
    match requested {
        ColorLevel::None => ResolvedColorLevel::None,
        ColorLevel::Basic16 => ResolvedColorLevel::Basic16,
        ColorLevel::Ansi256 => ResolvedColorLevel::Ansi256,
        ColorLevel::Truecolor => ResolvedColorLevel::Truecolor,
        ColorLevel::Auto => {
            if env.no_color.as_deref().is_some_and(|v| !v.is_empty()) {
                return ResolvedColorLevel::None;
            }
            if env
                .term
                .as_deref()
                .is_some_and(|t| t.trim().eq_ignore_ascii_case("dumb"))
            {
                return ResolvedColorLevel::None;
            }
            if env.colorterm.as_deref().is_some_and(is_truecolor_hint) {
                return ResolvedColorLevel::Truecolor;
            }
            if let Some(term) = env.term.as_deref() {
                if is_truecolor_hint(term) {
                    return ResolvedColorLevel::Truecolor;
                }
                if contains_ascii_ignore_case(term, "256color") {
                    return ResolvedColorLevel::Ansi256;
                }
            }
            ResolvedColorLevel::Basic16
        }
    }
}

/// Resolves `requested` using the current process environment when [`ColorLevel::Auto`] is selected.
#[must_use]
pub fn detect_color_level(requested: ColorLevel) -> ResolvedColorLevel {
    match requested {
        ColorLevel::Auto => resolve_color_level(requested, &ColorEnv::from_env()),
        other => resolve_color_level(other, &ColorEnv::default()),
    }
}

fn contains_ascii_ignore_case(haystack: &str, needle: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || h.len() < n.len() {
        return false;
    }
    h.windows(n.len())
        .any(|window| window.eq_ignore_ascii_case(n))
}

fn is_truecolor_hint(value: &str) -> bool {
    contains_ascii_ignore_case(value, "truecolor") || contains_ascii_ignore_case(value, "24bit")
}

const BASIC16_PALETTE: [(BasicColor, (u8, u8, u8)); 16] = [
    (BasicColor::Black, (0, 0, 0)),
    (BasicColor::Red, (128, 0, 0)),
    (BasicColor::Green, (0, 128, 0)),
    (BasicColor::Yellow, (128, 128, 0)),
    (BasicColor::Blue, (0, 0, 128)),
    (BasicColor::Magenta, (128, 0, 128)),
    (BasicColor::Cyan, (0, 128, 128)),
    (BasicColor::White, (192, 192, 192)),
    (BasicColor::BrightBlack, (128, 128, 128)),
    (BasicColor::BrightRed, (255, 0, 0)),
    (BasicColor::BrightGreen, (0, 255, 0)),
    (BasicColor::BrightYellow, (255, 255, 0)),
    (BasicColor::BrightBlue, (0, 0, 255)),
    (BasicColor::BrightMagenta, (255, 0, 255)),
    (BasicColor::BrightCyan, (0, 255, 255)),
    (BasicColor::BrightWhite, (255, 255, 255)),
];

const CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

/// Maps an xterm 256-color palette index (`0..=255`) to its canonical `(r, g, b)` triplet.
#[must_use]
pub const fn ansi256_to_rgb(index: u8) -> (u8, u8, u8) {
    if index < 16 {
        return BASIC16_PALETTE[index as usize].1;
    }
    if index < 232 {
        let idx = index - 16;
        let r = CUBE_LEVELS[(idx / 36) as usize];
        let g = CUBE_LEVELS[((idx % 36) / 6) as usize];
        let b = CUBE_LEVELS[(idx % 6) as usize];
        return (r, g, b);
    }
    let gray = 8 + 10 * (index - 232);
    (gray, gray, gray)
}

const fn squared_rgb_distance(a: (u8, u8, u8), b: (u8, u8, u8)) -> u32 {
    let dr = a.0 as i32 - b.0 as i32;
    let dg = a.1 as i32 - b.1 as i32;
    let db = a.2 as i32 - b.2 as i32;
    (dr * dr + dg * dg + db * db) as u32
}

/// Downsamples a 24-bit `(r, g, b)` color to the nearest fixed xterm-256 index (`16..=255`).
#[must_use]
pub fn rgb_to_ansi256(r: u8, g: u8, b: u8) -> u8 {
    let target = (r, g, b);
    let mut best_idx = 16u8;
    let mut best_dist = u32::MAX;

    for idx in 16u8..=255 {
        let dist = squared_rgb_distance(target, ansi256_to_rgb(idx));
        if dist < best_dist {
            best_dist = dist;
            best_idx = idx;
            if dist == 0 {
                break;
            }
        }
    }

    best_idx
}

/// Downsamples a 24-bit `(r, g, b)` color to the nearest standard [`BasicColor`].
#[must_use]
pub fn rgb_to_basic16(r: u8, g: u8, b: u8) -> BasicColor {
    let target = (r, g, b);
    let mut best_color = BasicColor::Black;
    let mut best_dist = u32::MAX;

    for &(color, rgb) in &BASIC16_PALETTE {
        let dist = squared_rgb_distance(target, rgb);
        if dist < best_dist {
            best_dist = dist;
            best_color = color;
            if dist == 0 {
                break;
            }
        }
    }

    best_color
}

/// Downsamples `color` to fit within `level`, returning `None` when `level == ResolvedColorLevel::None`.
#[must_use]
pub fn downsample_color(color: ColorSpec, level: ResolvedColorLevel) -> Option<ColorSpec> {
    match level {
        ResolvedColorLevel::None => None,
        ResolvedColorLevel::Truecolor => Some(color),
        ResolvedColorLevel::Ansi256 => match color {
            ColorSpec::Basic(_) | ColorSpec::Ansi256(_) => Some(color),
            ColorSpec::Rgb { r, g, b } => Some(ColorSpec::Ansi256(rgb_to_ansi256(r, g, b))),
        },
        ResolvedColorLevel::Basic16 => match color {
            ColorSpec::Basic(_) => Some(color),
            ColorSpec::Ansi256(index) => {
                if index < 16 {
                    Some(ColorSpec::Basic(BASIC16_PALETTE[usize::from(index)].0))
                } else {
                    let (r, g, b) = ansi256_to_rgb(index);
                    Some(ColorSpec::Basic(rgb_to_basic16(r, g, b)))
                }
            }
            ColorSpec::Rgb { r, g, b } => Some(ColorSpec::Basic(rgb_to_basic16(r, g, b))),
        },
    }
}

const fn basic_fg_code(color: BasicColor) -> u8 {
    match color {
        BasicColor::Black => 30,
        BasicColor::Red => 31,
        BasicColor::Green => 32,
        BasicColor::Yellow => 33,
        BasicColor::Blue => 34,
        BasicColor::Magenta => 35,
        BasicColor::Cyan => 36,
        BasicColor::White => 37,
        BasicColor::BrightBlack => 90,
        BasicColor::BrightRed => 91,
        BasicColor::BrightGreen => 92,
        BasicColor::BrightYellow => 93,
        BasicColor::BrightBlue => 94,
        BasicColor::BrightMagenta => 95,
        BasicColor::BrightCyan => 96,
        BasicColor::BrightWhite => 97,
    }
}

const fn basic_bg_code(color: BasicColor) -> u8 {
    basic_fg_code(color) + 10
}

fn push_sgr_color(out: &mut String, has_prev: &mut bool, color: ColorSpec, is_bg: bool) {
    if *has_prev {
        out.push(';');
    }
    *has_prev = true;

    match color {
        ColorSpec::Basic(basic) => {
            let code = if is_bg {
                basic_bg_code(basic)
            } else {
                basic_fg_code(basic)
            };
            let _ = write!(out, "{code}");
        }
        ColorSpec::Ansi256(index) => {
            let prefix = if is_bg { 48 } else { 38 };
            let _ = write!(out, "{prefix};5;{index}");
        }
        ColorSpec::Rgb { r, g, b } => {
            let prefix = if is_bg { 48 } else { 38 };
            let _ = write!(out, "{prefix};2;{r};{g};{b}");
        }
    }
}

/// Appends an ANSI SGR opening sequence for `fg`, `bg`, `bold`, and `dim` at `level`.
///
/// Returns `true` if a sequence was written (meaning the caller should append [`ANSI_RESET`]),
/// or `false` when `level == ResolvedColorLevel::None` or no attributes/colors were active.
pub fn write_sgr_open(
    out: &mut String,
    fg: Option<ColorSpec>,
    bg: Option<ColorSpec>,
    bold: bool,
    dim: bool,
    level: ResolvedColorLevel,
) -> bool {
    if level == ResolvedColorLevel::None {
        return false;
    }

    let resolved_fg = fg.and_then(|c| downsample_color(c, level));
    let resolved_bg = bg.and_then(|c| downsample_color(c, level));

    if !bold && !dim && resolved_fg.is_none() && resolved_bg.is_none() {
        return false;
    }

    out.push_str("\x1b[");
    let mut has_prev = false;

    if bold {
        out.push('1');
        has_prev = true;
    }
    if dim {
        if has_prev {
            out.push(';');
        }
        out.push('2');
        has_prev = true;
    }
    if let Some(fg_color) = resolved_fg {
        push_sgr_color(out, &mut has_prev, fg_color, false);
    }
    if let Some(bg_color) = resolved_bg {
        push_sgr_color(out, &mut has_prev, bg_color, true);
    }

    out.push('m');
    true
}

/// Appends an ST-terminated OSC 8 hyperlink opening sequence (`\x1b]8;;<url>\x1b\\`).
///
/// Defensively strips ASCII control characters and returns `false` if the resulting URL is empty.
pub fn write_osc8_open(out: &mut String, url: &str) -> bool {
    let Some(clean) = sanitize_hyperlink_url(url, false) else {
        return false;
    };
    let _ = write!(out, "\x1b]8;;{clean}\x1b\\");
    true
}

/// Formats `text` with optional SGR styling (honoring `level`) and ST-terminated OSC 8 hyperlink.
///
/// Returns an empty string when `text` is empty. When `level == ResolvedColorLevel::None`,
/// all SGR sequences are omitted while sanitized OSC 8 hyperlinks are preserved.
#[must_use]
pub fn format_styled_text(
    text: &str,
    fg: Option<ColorSpec>,
    bg: Option<ColorSpec>,
    bold: bool,
    dim: bool,
    hyperlink: Option<&str>,
    level: ResolvedColorLevel,
) -> String {
    if text.is_empty() {
        return String::new();
    }

    let mut out = String::with_capacity(text.len() + 32);
    let has_osc8 = hyperlink.is_some_and(|url| write_osc8_open(&mut out, url));
    let has_sgr = write_sgr_open(&mut out, fg, bg, bold, dim, level);
    out.push_str(text);
    if has_sgr {
        out.push_str(ANSI_RESET);
    }
    if has_osc8 {
        out.push_str(OSC8_CLOSE);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_color_level_handles_explicit_overrides_and_auto_env() {
        let truecolor_env = ColorEnv {
            no_color: None,
            colorterm: Some("truecolor".to_owned()),
            term: Some("xterm-256color".to_owned()),
        };

        assert_eq!(
            resolve_color_level(ColorLevel::None, &truecolor_env),
            ResolvedColorLevel::None
        );
        assert_eq!(
            resolve_color_level(ColorLevel::Basic16, &truecolor_env),
            ResolvedColorLevel::Basic16
        );
        assert_eq!(
            resolve_color_level(ColorLevel::Ansi256, &truecolor_env),
            ResolvedColorLevel::Ansi256
        );
        assert_eq!(
            resolve_color_level(ColorLevel::Truecolor, &ColorEnv::default()),
            ResolvedColorLevel::Truecolor
        );

        assert_eq!(
            resolve_color_level(
                ColorLevel::Auto,
                &ColorEnv {
                    no_color: Some("1".to_owned()),
                    colorterm: Some("truecolor".to_owned()),
                    term: Some("xterm-256color".to_owned()),
                },
            ),
            ResolvedColorLevel::None
        );
        // Empty NO_COLOR is ignored per no-color.org
        assert_eq!(
            resolve_color_level(
                ColorLevel::Auto,
                &ColorEnv {
                    no_color: Some(String::new()),
                    colorterm: Some("24bit".to_owned()),
                    term: None,
                },
            ),
            ResolvedColorLevel::Truecolor
        );
        assert_eq!(
            resolve_color_level(
                ColorLevel::Auto,
                &ColorEnv {
                    no_color: None,
                    colorterm: Some("truecolor".to_owned()),
                    term: Some("dumb".to_owned()),
                },
            ),
            ResolvedColorLevel::None
        );
        assert_eq!(
            resolve_color_level(ColorLevel::Auto, &truecolor_env),
            ResolvedColorLevel::Truecolor
        );
        assert_eq!(
            resolve_color_level(
                ColorLevel::Auto,
                &ColorEnv {
                    no_color: None,
                    colorterm: None,
                    term: Some("xterm-256color".to_owned()),
                },
            ),
            ResolvedColorLevel::Ansi256
        );
        assert_eq!(
            resolve_color_level(ColorLevel::Auto, &ColorEnv::default()),
            ResolvedColorLevel::Basic16
        );
    }

    #[test]
    fn ansi256_palette_and_rgb_downsampling_are_accurate() {
        assert_eq!(ansi256_to_rgb(0), (0, 0, 0));
        assert_eq!(ansi256_to_rgb(15), (255, 255, 255));
        assert_eq!(ansi256_to_rgb(16), (0, 0, 0));
        assert_eq!(ansi256_to_rgb(196), (255, 0, 0));
        assert_eq!(ansi256_to_rgb(202), (255, 95, 0));
        assert_eq!(ansi256_to_rgb(231), (255, 255, 255));
        assert_eq!(ansi256_to_rgb(232), (8, 8, 8));
        assert_eq!(ansi256_to_rgb(240), (88, 88, 88));
        assert_eq!(ansi256_to_rgb(255), (238, 238, 238));

        assert_eq!(rgb_to_ansi256(255, 85, 0), 202);
        assert_eq!(rgb_to_ansi256(128, 128, 128), 244);
        assert_eq!(rgb_to_ansi256(0, 0, 0), 16);
        assert_eq!(rgb_to_ansi256(255, 255, 255), 231);

        assert_eq!(rgb_to_basic16(255, 85, 0), BasicColor::BrightRed);
        assert_eq!(rgb_to_basic16(0, 250, 0), BasicColor::BrightGreen);
        assert_eq!(rgb_to_basic16(0, 0, 128), BasicColor::Blue);

        let orange = ColorSpec::Rgb {
            r: 255,
            g: 85,
            b: 0,
        };
        assert_eq!(
            downsample_color(orange, ResolvedColorLevel::Truecolor),
            Some(orange)
        );
        assert_eq!(
            downsample_color(orange, ResolvedColorLevel::Ansi256),
            Some(ColorSpec::Ansi256(202))
        );
        assert_eq!(
            downsample_color(orange, ResolvedColorLevel::Basic16),
            Some(ColorSpec::Basic(BasicColor::BrightRed))
        );
        assert_eq!(downsample_color(orange, ResolvedColorLevel::None), None);

        assert_eq!(
            downsample_color(ColorSpec::Ansi256(240), ResolvedColorLevel::Basic16),
            Some(ColorSpec::Basic(BasicColor::BrightBlack))
        );
        assert_eq!(
            downsample_color(ColorSpec::Ansi256(14), ResolvedColorLevel::Basic16),
            Some(ColorSpec::Basic(BasicColor::BrightCyan))
        );
    }

    #[test]
    fn format_styled_text_emits_expected_sgr_and_osc8_across_levels() {
        let fg = Some(ColorSpec::Rgb {
            r: 255,
            g: 85,
            b: 0,
        });
        let bg = Some(ColorSpec::Ansi256(240));
        let url = Some("https://example.com/status");

        let tc = format_styled_text("ok", fg, bg, true, true, url, ResolvedColorLevel::Truecolor);
        assert_eq!(
            tc,
            "\x1b]8;;https://example.com/status\x1b\\\x1b[1;2;38;2;255;85;0;48;5;240mok\x1b[0m\x1b]8;;\x1b\\"
        );

        let c256 = format_styled_text("ok", fg, bg, false, false, url, ResolvedColorLevel::Ansi256);
        assert_eq!(
            c256,
            "\x1b]8;;https://example.com/status\x1b\\\x1b[38;5;202;48;5;240mok\x1b[0m\x1b]8;;\x1b\\"
        );

        let c16 = format_styled_text("ok", fg, bg, true, false, None, ResolvedColorLevel::Basic16);
        assert_eq!(c16, "\x1b[1;91;100mok\x1b[0m");

        let none = format_styled_text("ok", fg, bg, true, true, url, ResolvedColorLevel::None);
        assert_eq!(
            none,
            "\x1b]8;;https://example.com/status\x1b\\ok\x1b]8;;\x1b\\"
        );

        // Plain unstyled text omits SGR reset
        let plain = format_styled_text(
            "plain",
            None,
            None,
            false,
            false,
            None,
            ResolvedColorLevel::Truecolor,
        );
        assert_eq!(plain, "plain");

        // Control characters in hyperlink URL are sanitized defensively
        let mut osc_buf = String::new();
        assert!(write_osc8_open(
            &mut osc_buf,
            "https://example.com/\x1b[31m\x07path"
        ));
        assert_eq!(osc_buf, "\x1b]8;;https://example.com/[31mpath\x1b\\");
        assert!(!write_osc8_open(&mut osc_buf, "  \x1b\x07\n "));
    }
}
