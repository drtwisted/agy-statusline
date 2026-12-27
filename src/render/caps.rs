//! Pure element cap symbol resolution, auto pill-blend coloring, directional glyph
//! reflection (`CenterMode::Mirror`), and deterministic Nerd Font Off PUA degradation.

use unicode_segmentation::UnicodeSegmentation;

use crate::config::{BasicColor, ColorSpec, GlobalConfig, WidgetInstance};
use crate::render::style::ResolvedStyle;
pub use crate::render::style::outer_bar_bg;
use crate::render::width::strip_ansi;

/// Which edge of a widget or capsule a cap occupies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CapSide {
    /// Leading (`start_cap`) edge.
    Start,
    /// Trailing (`end_cap`) edge.
    End,
}

/// Sanitized, styled cap ready to be emitted as a rendered run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCap {
    /// Sanitized (and optionally mirrored / degraded) cap text.
    pub text: String,
    /// Resolved terminal style for the cap run.
    pub style: ResolvedStyle,
}

impl ResolvedCap {
    /// Constructs a [`ResolvedCap`] from rendered `text` and `style`.
    #[must_use]
    pub fn new(text: impl Into<String>, style: ResolvedStyle) -> Self {
        Self {
            text: text.into(),
            style,
        }
    }
}

/// Strips ANSI escape sequences and Unicode control characters from a cap or separator symbol.
#[must_use]
pub fn sanitize_symbol(raw: &str) -> String {
    let stripped = strip_ansi(raw);
    stripped.chars().filter(|ch| !ch.is_control()).collect()
}

/// Resolves the effective cap symbol for `side` (`instance` overrides `globals`,
/// `Some("")` suppresses inheritance, empty sanitized results return `None`).
#[must_use]
pub fn resolve_cap_symbol(
    instance: &WidgetInstance,
    globals: &GlobalConfig,
    side: CapSide,
) -> Option<String> {
    let raw = match side {
        CapSide::Start => instance
            .start_cap
            .as_deref()
            .or(globals.start_cap.as_deref()),
        CapSide::End => instance.end_cap.as_deref().or(globals.end_cap.as_deref()),
    }?;
    let sanitized = sanitize_symbol(raw);
    if sanitized.is_empty() {
        None
    } else {
        Some(sanitized)
    }
}

/// Resolves the explicit cap foreground override for `side` (`instance` before `globals`).
#[must_use]
pub const fn resolve_cap_fg(
    instance: &WidgetInstance,
    globals: &GlobalConfig,
    side: CapSide,
) -> Option<ColorSpec> {
    match side {
        CapSide::Start => match instance.start_cap_fg {
            Some(fg) => Some(fg),
            None => globals.start_cap_fg,
        },
        CapSide::End => match instance.end_cap_fg {
            Some(fg) => Some(fg),
            None => globals.end_cap_fg,
        },
    }
}

/// Resolves cap styling from an optional explicit foreground override and the widget's base style.
///
/// Precedence:
/// 1. `explicit_fg` on `outer_bar_bg(globals)` (`bold: false, dim: false`).
/// 2. Auto pill-blend: `fg = widget_base_style.bg` on `outer_bar_bg(globals)` (`bold: false, dim: false`)
///    when `widget_base_style.bg` is present and distinct from `outer_bar_bg(globals)`.
/// 3. Fallback: `fg = widget_base_style.fg` on `outer_bar_bg(globals)` (`bold: false, dim: widget_base_style.dim`).
#[must_use]
pub const fn resolve_cap_style_for_fg(
    explicit_fg: Option<ColorSpec>,
    globals: &GlobalConfig,
    widget_base_style: ResolvedStyle,
) -> ResolvedStyle {
    let cap_bg = outer_bar_bg(globals);
    if explicit_fg.is_some() {
        ResolvedStyle {
            fg: explicit_fg,
            bg: cap_bg,
            bold: false,
            dim: false,
        }
    } else if has_distinct_bg(widget_base_style.bg, cap_bg) {
        ResolvedStyle {
            fg: widget_base_style.bg,
            bg: cap_bg,
            bold: false,
            dim: false,
        }
    } else {
        ResolvedStyle {
            fg: widget_base_style.fg,
            bg: cap_bg,
            bold: false,
            dim: widget_base_style.dim,
        }
    }
}

const fn has_distinct_bg(widget_bg: Option<ColorSpec>, bar_bg: Option<ColorSpec>) -> bool {
    let Some(wbg) = widget_bg else {
        return false;
    };
    let Some(bbg) = bar_bg else {
        return true;
    };
    !color_spec_eq(wbg, bbg)
}

const fn color_spec_eq(a: ColorSpec, b: ColorSpec) -> bool {
    match (a, b) {
        (ColorSpec::Basic(x), ColorSpec::Basic(y)) => x as u8 == y as u8,
        (ColorSpec::Ansi256(x), ColorSpec::Ansi256(y)) => x == y,
        (
            ColorSpec::Rgb {
                r: r1,
                g: g1,
                b: b1,
            },
            ColorSpec::Rgb {
                r: r2,
                g: g2,
                b: b2,
            },
        ) => r1 == r2 && g1 == g2 && b1 == b2,
        _ => false,
    }
}

/// Resolves the [`ResolvedStyle`] for `instance`'s cap on `side`.
#[must_use]
pub const fn resolve_cap_style(
    instance: &WidgetInstance,
    globals: &GlobalConfig,
    widget_base_style: ResolvedStyle,
    side: CapSide,
) -> ResolvedStyle {
    resolve_cap_style_for_fg(
        resolve_cap_fg(instance, globals, side),
        globals,
        widget_base_style,
    )
}

/// Returns `true` when `ch` is a solid cap glyph (solid Powerline PUA, half-block, or corner
/// triangle) whose shape implies a filled capsule surface under `CapsuleFillMode::Auto`.
#[must_use]
pub const fn is_solid_cap_glyph(ch: char) -> bool {
    is_solid_pua_cap(ch) || matches!(ch, '▌' | '▐' | '◢' | '◣' | '◤' | '◥')
}

/// Returns `true` when `symbol` contains at least one solid cap glyph after sanitizing ANSI
/// escapes and control characters.
#[must_use]
pub fn contains_solid_cap_glyph(symbol: &str) -> bool {
    sanitize_symbol(symbol).chars().any(is_solid_cap_glyph)
}

const fn is_inward_cutout_char(ch: char, side: CapSide) -> bool {
    match side {
        CapSide::Start => matches!(
            ch,
            '\u{e0b0}'
                | '\u{e0b4}'
                | '\u{e0b8}'
                | '\u{e0bc}'
                | '\u{e0c0}'
                | '\u{e0c4}'
                | '\u{e0c8}'
                | '\u{e0cc}'
                | '\u{e0d4}'
                | '▌'
                | '◤'
                | '◣'
        ),
        CapSide::End => matches!(
            ch,
            '\u{e0b2}'
                | '\u{e0b6}'
                | '\u{e0ba}'
                | '\u{e0be}'
                | '\u{e0c2}'
                | '\u{e0c6}'
                | '\u{e0ca}'
                | '\u{e0ce}'
                | '\u{e0d2}'
                | '▐'
                | '◥'
                | '◢'
        ),
    }
}

/// Returns `true` when `symbol` (after sanitizing ANSI escapes and control characters) contains a
/// directional solid cap whose filled face sits away from the widget body on `side`, requiring
/// inverted cutout coloring (`fg = cutout_fg`, `bg = widget.bg`).
#[must_use]
pub fn is_inward_cutout_cap(symbol: &str, side: CapSide) -> bool {
    sanitize_symbol(symbol)
        .chars()
        .any(|ch| is_inward_cutout_char(ch, side))
}

/// Maps the first solid cap glyph in `symbol` to its matching thin Powerline divider glyph
/// (falling back to `"│"` for solid glyphs without a dedicated thin counterpart or non-solid
/// strings).
#[must_use]
pub fn thin_divider_for_solid_cap(symbol: &str) -> &'static str {
    let sanitized = sanitize_symbol(symbol);
    let Some(first_solid) = sanitized.chars().find(|&ch| is_solid_cap_glyph(ch)) else {
        return "│";
    };
    match first_solid {
        '\u{e0b0}' => "\u{e0b1}",
        '\u{e0b2}' => "\u{e0b3}",
        '\u{e0b4}' => "\u{e0b5}",
        '\u{e0b6}' => "\u{e0b7}",
        '\u{e0b8}' => "\u{e0b9}",
        '\u{e0ba}' => "\u{e0bb}",
        '\u{e0bc}' => "\u{e0bd}",
        '\u{e0be}' => "\u{e0bf}",
        '\u{e0c0}' => "\u{e0c1}",
        '\u{e0c2}' => "\u{e0c3}",
        '\u{e0c4}' => "\u{e0c5}",
        '\u{e0c6}' => "\u{e0c7}",
        _ => "│",
    }
}

/// Resolves the foreground color painted onto an inward cutout cap glyph so the notch matches the
/// outer canvas: `outer_bar_bg(globals) -> palette.bg -> BasicColor::Black`.
#[must_use]
pub const fn cutout_fg_for_globals(globals: &GlobalConfig) -> ColorSpec {
    if let Some(bar_bg) = outer_bar_bg(globals) {
        return bar_bg;
    }
    match globals.palette {
        Some(ref palette) => match palette.bg {
            Some(palette_bg) => palette_bg,
            None => ColorSpec::Basic(BasicColor::Black),
        },
        None => ColorSpec::Basic(BasicColor::Black),
    }
}

/// Resolves cap styling for `symbol` on `side` with automatic inward cutout inversion.
///
/// Precedence:
/// 1. When `symbol` is an inward cutout cap on `side` and `widget_base_style.bg` is present and
///    distinct from `outer_bar_bg(globals)`:
///    - `explicit_fg` (if present) or `Some(cutout_fg_for_globals(globals))` on
///      `bg = widget_base_style.bg` (`bold: false, dim: false`).
/// 2. Otherwise delegates to [`resolve_cap_style_for_fg`] (explicit override -> outward pill-blend
///    -> `widget_base_style.fg` fallback on `outer_bar_bg(globals)`).
#[must_use]
pub fn resolve_cap_style_for_symbol(
    symbol: &str,
    side: CapSide,
    explicit_fg: Option<ColorSpec>,
    globals: &GlobalConfig,
    widget_base_style: ResolvedStyle,
) -> ResolvedStyle {
    let cap_bg = outer_bar_bg(globals);
    if is_inward_cutout_cap(symbol, side) && has_distinct_bg(widget_base_style.bg, cap_bg) {
        return ResolvedStyle {
            fg: explicit_fg.or_else(|| Some(cutout_fg_for_globals(globals))),
            bg: widget_base_style.bg,
            bold: false,
            dim: false,
        };
    }

    resolve_cap_style_for_fg(explicit_fg, globals, widget_base_style)
}

const fn mirror_glyph(ch: char) -> char {
    match ch {
        // Powerline / Nerd Font directional pairs
        '\u{e0b0}' => '\u{e0b2}',
        '\u{e0b2}' => '\u{e0b0}',
        '\u{e0b1}' => '\u{e0b3}',
        '\u{e0b3}' => '\u{e0b1}',
        '\u{e0b4}' => '\u{e0b6}',
        '\u{e0b6}' => '\u{e0b4}',
        '\u{e0b5}' => '\u{e0b7}',
        '\u{e0b7}' => '\u{e0b5}',
        '\u{e0b8}' => '\u{e0ba}',
        '\u{e0ba}' => '\u{e0b8}',
        '\u{e0b9}' => '\u{e0bb}',
        '\u{e0bb}' => '\u{e0b9}',
        '\u{e0bc}' => '\u{e0be}',
        '\u{e0be}' => '\u{e0bc}',
        '\u{e0bd}' => '\u{e0bf}',
        '\u{e0bf}' => '\u{e0bd}',
        '\u{e0c0}' => '\u{e0c2}',
        '\u{e0c2}' => '\u{e0c0}',
        '\u{e0c1}' => '\u{e0c3}',
        '\u{e0c3}' => '\u{e0c1}',
        '\u{e0c4}' => '\u{e0c6}',
        '\u{e0c6}' => '\u{e0c4}',
        '\u{e0c5}' => '\u{e0c7}',
        '\u{e0c7}' => '\u{e0c5}',
        '\u{e0c8}' => '\u{e0ca}',
        '\u{e0ca}' => '\u{e0c8}',
        '\u{e0cc}' => '\u{e0ce}',
        '\u{e0ce}' => '\u{e0cc}',
        '\u{e0d2}' => '\u{e0d4}',
        '\u{e0d4}' => '\u{e0d2}',
        // Half-blocks
        '▌' => '▐',
        '▐' => '▌',
        // Paired brackets, chevrons, corner triangles, and slashes
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '‹' => '›',
        '›' => '‹',
        '«' => '»',
        '»' => '«',
        '⟨' => '⟩',
        '⟩' => '⟨',
        '◤' => '◥',
        '◥' => '◤',
        '◣' => '◢',
        '◢' => '◣',
        '/' => '\\',
        '\\' => '/',
        other => other,
    }
}

/// Reflects directional glyphs horizontally and reverses grapheme order for multi-grapheme caps.
///
/// The mapping is an involution (`mirror_cap_str(&mirror_cap_str(s)) == s`) and preserves display
/// width across all paired Powerline, half-block, bracket, chevron, triangle, and slash glyphs.
#[must_use]
pub fn mirror_cap_str(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for grapheme in input.graphemes(true).rev() {
        let mut chars = grapheme.chars();
        if let (Some(ch), None) = (chars.next(), chars.next()) {
            out.push(mirror_glyph(ch));
        } else {
            out.push_str(grapheme);
        }
    }
    out
}

const fn is_bmp_pua(ch: char) -> bool {
    matches!(ch, '\u{e000}'..='\u{f8ff}')
}

const fn is_solid_pua_cap(ch: char) -> bool {
    matches!(
        ch,
        '\u{e0b0}'
            | '\u{e0b2}'
            | '\u{e0b4}'
            | '\u{e0b6}'
            | '\u{e0b8}'
            | '\u{e0ba}'
            | '\u{e0bc}'
            | '\u{e0be}'
            | '\u{e0c0}'
            | '\u{e0c2}'
            | '\u{e0c4}'
            | '\u{e0c6}'
            | '\u{e0c8}'
            | '\u{e0ca}'
            | '\u{e0cc}'
            | '\u{e0ce}'
            | '\u{e0d2}'
            | '\u{e0d4}'
    )
}

const fn map_thin_pua_separator(ch: char) -> Option<char> {
    match ch {
        '\u{e0b1}' | '\u{e0b3}' => Some('│'),
        '\u{e0b5}' | '\u{e0b7}' | '\u{e0c1}' | '\u{e0c3}' => Some('·'),
        '\u{e0b9}' | '\u{e0bb}' => Some('/'),
        '\u{e0bd}' | '\u{e0bf}' => Some('\\'),
        _ => None,
    }
}

/// Degrades BMP PUA (`U+E000..=U+F8FF`) glyphs in a cap string for Nerd Font Off terminals.
///
/// - Solid PUA Powerline/pill caps become a 1-cell `' '` when `has_distinct_widget_bg` is `true`,
///   or empty when `false`.
/// - Thin PUA separators map deterministically to `'│'`, `'·'`, `'/'`, or `'\\'`.
/// - All other BMP PUA codepoints are stripped cleanly.
#[must_use]
pub fn degrade_cap_for_nerd_font_off(raw: &str, has_distinct_widget_bg: bool) -> String {
    let sanitized = sanitize_symbol(raw);
    let mut out = String::with_capacity(sanitized.len());
    for ch in sanitized.chars() {
        if is_solid_pua_cap(ch) {
            if has_distinct_widget_bg {
                out.push(' ');
            }
        } else if let Some(mapped) = map_thin_pua_separator(ch) {
            out.push(mapped);
        } else if is_bmp_pua(ch) {
            // Strip unknown BMP PUA codepoints cleanly.
        } else {
            out.push(ch);
        }
    }
    out
}

/// Degrades BMP PUA (`U+E000..=U+F8FF`) glyphs in a separator string for Nerd Font Off terminals.
///
/// Maps thin PUA separators deterministically to `'│'`, `'·'`, `'/'`, or `'\\'` and strips all
/// other BMP PUA codepoints.
#[must_use]
pub fn degrade_separator_for_nerd_font_off(raw: &str) -> String {
    degrade_cap_for_nerd_font_off(raw, false)
}

/// Resolves a cap slot from an explicit symbol and foreground override, handling sanitization,
/// optional `CenterMode::Mirror` reflection, Nerd Font Off PUA degradation, and auto pill-blend
/// styling.
///
/// Returns `None` if the resolved cap text is empty after sanitization and degradation.
#[must_use]
pub fn resolve_cap_for_slot(
    raw_symbol: &str,
    explicit_fg: Option<ColorSpec>,
    globals: &GlobalConfig,
    widget_base_style: ResolvedStyle,
    mirror_glyphs: bool,
    nerd_font: bool,
) -> Option<ResolvedCap> {
    let sanitized = sanitize_symbol(raw_symbol);
    if sanitized.is_empty() {
        return None;
    }

    let oriented = if mirror_glyphs {
        mirror_cap_str(&sanitized)
    } else {
        sanitized
    };

    if nerd_font {
        let style = resolve_cap_style_for_fg(explicit_fg, globals, widget_base_style);
        return Some(ResolvedCap::new(oriented, style));
    }

    let distinct_bg = has_distinct_bg(widget_base_style.bg, outer_bar_bg(globals));
    let had_solid_pua = oriented.chars().any(is_solid_pua_cap);
    let text = degrade_cap_for_nerd_font_off(&oriented, distinct_bg);
    if text.is_empty() {
        return None;
    }

    let style = if had_solid_pua && distinct_bg {
        ResolvedStyle {
            fg: widget_base_style.fg,
            bg: widget_base_style.bg,
            bold: false,
            dim: false,
        }
    } else {
        resolve_cap_style_for_fg(explicit_fg, globals, widget_base_style)
    };

    Some(ResolvedCap::new(text, style))
}

/// Side-aware variant of [`resolve_cap_for_slot`] that evaluates automatic inward cutout
/// inversion on the post-mirror glyph at `side`.
///
/// Returns `None` if the resolved cap text is empty after sanitization and degradation.
#[must_use]
pub fn resolve_cap_for_slot_on_side(
    raw_symbol: &str,
    side: CapSide,
    explicit_fg: Option<ColorSpec>,
    globals: &GlobalConfig,
    widget_base_style: ResolvedStyle,
    mirror_glyphs: bool,
    nerd_font: bool,
) -> Option<ResolvedCap> {
    let sanitized = sanitize_symbol(raw_symbol);
    if sanitized.is_empty() {
        return None;
    }

    let oriented = if mirror_glyphs {
        mirror_cap_str(&sanitized)
    } else {
        sanitized
    };

    if nerd_font {
        let style =
            resolve_cap_style_for_symbol(&oriented, side, explicit_fg, globals, widget_base_style);
        return Some(ResolvedCap::new(oriented, style));
    }

    let distinct_bg = has_distinct_bg(widget_base_style.bg, outer_bar_bg(globals));
    let had_solid_pua = oriented.chars().any(is_solid_pua_cap);
    let text = degrade_cap_for_nerd_font_off(&oriented, distinct_bg);
    if text.is_empty() {
        return None;
    }

    let style = if had_solid_pua && distinct_bg {
        ResolvedStyle {
            fg: widget_base_style.fg,
            bg: widget_base_style.bg,
            bold: false,
            dim: false,
        }
    } else {
        resolve_cap_style_for_symbol(&oriented, side, explicit_fg, globals, widget_base_style)
    };

    Some(ResolvedCap::new(text, style))
}

/// Resolves the single boundary transition run between two adjacent capsules in a
/// `CapJoinMode::Chained` run.
///
/// - When `left_style.bg == right_bg`: emits the matching thin Powerline divider
///   ([`thin_divider_for_solid_cap`], degraded via [`degrade_separator_for_nerd_font_off`] when
///   `!nerd_font` with `"│"` fallback) styled with
///   `fg = palette.separator.or(palette.muted).or(left_style.fg)` on `bg = left_style.bg`
///   (`bold: false, dim: false`).
/// - When `left_style.bg != right_bg`:
///   - Under Nerd Font Off, solid PUA transition glyphs return `None` (clean adjacent color
///     blocks, zero BMP PUA); non-PUA glyphs degrade via [`degrade_cap_for_nerd_font_off`].
///   - For left-pointing solids (`is_inward_cutout_cap(&oriented, CapSide::End)`), emits
///     `fg = right_bg, bg = left_style.bg`; otherwise emits `fg = left_style.bg, bg = right_bg`
///     (`bold: false, dim: false`).
#[must_use]
pub fn resolve_chained_boundary(
    raw_glyph: &str,
    left_style: ResolvedStyle,
    right_bg: Option<ColorSpec>,
    globals: &GlobalConfig,
    mirror_glyphs: bool,
    nerd_font: bool,
) -> Option<ResolvedCap> {
    let sanitized = sanitize_symbol(raw_glyph);
    let base = if sanitized.is_empty() {
        "\u{e0b0}".to_owned()
    } else {
        sanitized
    };
    let oriented = if mirror_glyphs {
        mirror_cap_str(&base)
    } else {
        base
    };

    if left_style.bg == right_bg {
        let thin_raw = thin_divider_for_solid_cap(&oriented);
        let text = if nerd_font {
            thin_raw.to_owned()
        } else {
            let degraded = degrade_separator_for_nerd_font_off(thin_raw);
            if degraded.is_empty() {
                "│".to_owned()
            } else {
                degraded
            }
        };
        let fg = globals
            .palette
            .as_ref()
            .and_then(|palette| palette.separator.or(palette.muted))
            .or(left_style.fg);
        return Some(ResolvedCap::new(
            text,
            ResolvedStyle {
                fg,
                bg: left_style.bg,
                bold: false,
                dim: false,
            },
        ));
    }

    let text = if nerd_font {
        oriented
    } else if oriented.chars().any(is_solid_pua_cap) {
        return None;
    } else {
        let degraded = degrade_cap_for_nerd_font_off(&oriented, false);
        if degraded.is_empty() {
            return None;
        }
        degraded
    };

    let (fg, bg) = if is_inward_cutout_cap(&text, CapSide::End) {
        (right_bg, left_style.bg)
    } else {
        (left_style.bg, right_bg)
    };

    Some(ResolvedCap::new(
        text,
        ResolvedStyle {
            fg,
            bg,
            bold: false,
            dim: false,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{BasicColor, ThemePalette};
    use crate::render::width::display_width_plain;

    fn has_bmp_pua(s: &str) -> bool {
        s.chars().any(is_bmp_pua)
    }

    fn theme_globals(use_theme_bg: bool, palette_bg: Option<ColorSpec>) -> GlobalConfig {
        GlobalConfig {
            use_theme_bg,
            palette: Some(ThemePalette {
                bg: palette_bg,
                ..ThemePalette::default()
            }),
            ..GlobalConfig::default()
        }
    }

    #[test]
    fn cap_symbol_resolution_handles_inheritance_suppression_override_and_sanitization() {
        let globals = GlobalConfig {
            start_cap: Some("\u{e0b6}".to_owned()),
            end_cap: Some("\x1b[31m\u{e0b4}\x07\n".to_owned()),
            ..GlobalConfig::default()
        };

        // None inherits from globals
        let inherit = WidgetInstance::new("model");
        assert_eq!(
            resolve_cap_symbol(&inherit, &globals, CapSide::Start).as_deref(),
            Some("\u{e0b6}")
        );
        assert_eq!(
            resolve_cap_symbol(&inherit, &globals, CapSide::End).as_deref(),
            Some("\u{e0b4}")
        );

        // Some("") suppresses global cap
        let suppressed = WidgetInstance::new("model").with_start_cap("");
        assert_eq!(
            resolve_cap_symbol(&suppressed, &globals, CapSide::Start),
            None
        );

        // Control/ANSI-only override also sanitizes to None
        let control_only = WidgetInstance::new("model").with_start_cap("\x1b[1m\r\n\t\x00");
        assert_eq!(
            resolve_cap_symbol(&control_only, &globals, CapSide::Start),
            None
        );

        // Explicit symbol overrides global and strips embedded escapes/controls
        let overridden = WidgetInstance::new("model")
            .with_start_cap("\x1b]0;title\x07▌\x7f")
            .with_end_cap("▐");
        assert_eq!(
            resolve_cap_symbol(&overridden, &globals, CapSide::Start).as_deref(),
            Some("▌")
        );
        assert_eq!(
            resolve_cap_symbol(&overridden, &globals, CapSide::End).as_deref(),
            Some("▐")
        );
    }

    #[test]
    fn outer_bar_bg_respects_use_theme_bg_and_ignores_globals_bg() {
        let bg = ColorSpec::Rgb {
            r: 0x1e,
            g: 0x1e,
            b: 0x2e,
        };
        let mut globals = theme_globals(false, Some(bg));
        globals.bg = Some(ColorSpec::Basic(BasicColor::Blue));
        assert_eq!(outer_bar_bg(&globals), None);

        globals.use_theme_bg = true;
        assert_eq!(outer_bar_bg(&globals), Some(bg));

        globals.palette = None;
        assert_eq!(outer_bar_bg(&globals), None);
    }

    #[test]
    fn resolve_cap_style_pill_blends_falls_back_on_same_bg_and_honors_overrides() {
        let bar_bg = ColorSpec::Rgb {
            r: 0x1e,
            g: 0x1e,
            b: 0x2e,
        };
        let pill_bg = ColorSpec::Rgb {
            r: 0x31,
            g: 0x32,
            b: 0x44,
        };
        let widget_fg = ColorSpec::Basic(BasicColor::BrightWhite);
        let widget_style = ResolvedStyle {
            fg: Some(widget_fg),
            bg: Some(pill_bg),
            bold: true,
            dim: true,
        };

        let instance = WidgetInstance::new("model");

        // Transparent bar: auto pill-blend fg=widget.bg, bg=None, non-bold, non-dim
        let transparent_globals = theme_globals(false, Some(bar_bg));
        assert_eq!(
            resolve_cap_style(
                &instance,
                &transparent_globals,
                widget_style,
                CapSide::Start
            ),
            ResolvedStyle {
                fg: Some(pill_bg),
                bg: None,
                bold: false,
                dim: false,
            }
        );

        // Themed bar with distinct widget bg: auto pill-blend fg=widget.bg, bg=palette.bg
        let themed_globals = theme_globals(true, Some(bar_bg));
        assert_eq!(
            resolve_cap_style(&instance, &themed_globals, widget_style, CapSide::Start),
            ResolvedStyle {
                fg: Some(pill_bg),
                bg: Some(bar_bg),
                bold: false,
                dim: false,
            }
        );

        // Same-bg widget (widget.bg == outer_bar_bg): falls back to widget.fg and preserves dim
        let same_bg_widget = ResolvedStyle {
            fg: Some(widget_fg),
            bg: Some(bar_bg),
            bold: true,
            dim: true,
        };
        assert_eq!(
            resolve_cap_style(&instance, &themed_globals, same_bg_widget, CapSide::Start),
            ResolvedStyle {
                fg: Some(widget_fg),
                bg: Some(bar_bg),
                bold: false,
                dim: true,
            }
        );

        // Transparent widget (widget.bg == None): falls back to widget.fg on outer_bar_bg
        let no_bg_widget = ResolvedStyle {
            fg: Some(widget_fg),
            bg: None,
            bold: true,
            dim: true,
        };
        assert_eq!(
            resolve_cap_style(&instance, &themed_globals, no_bg_widget, CapSide::End),
            ResolvedStyle {
                fg: Some(widget_fg),
                bg: Some(bar_bg),
                bold: false,
                dim: true,
            }
        );

        // Explicit global override beats auto pill-blend; instance override beats global override
        let global_fg = ColorSpec::Basic(BasicColor::Cyan);
        let instance_fg = ColorSpec::Basic(BasicColor::Yellow);
        let mut globals_with_fg = themed_globals;
        globals_with_fg.start_cap_fg = Some(global_fg);
        globals_with_fg.end_cap_fg = Some(global_fg);

        assert_eq!(
            resolve_cap_style(&instance, &globals_with_fg, widget_style, CapSide::Start),
            ResolvedStyle {
                fg: Some(global_fg),
                bg: Some(bar_bg),
                bold: false,
                dim: false,
            }
        );

        let override_inst = instance.with_start_cap_fg(instance_fg);
        assert_eq!(
            resolve_cap_style(
                &override_inst,
                &globals_with_fg,
                widget_style,
                CapSide::Start
            ),
            ResolvedStyle {
                fg: Some(instance_fg),
                bg: Some(bar_bg),
                bold: false,
                dim: false,
            }
        );
        // End side still inherits global override
        assert_eq!(
            resolve_cap_style(&override_inst, &globals_with_fg, widget_style, CapSide::End).fg,
            Some(global_fg)
        );
    }

    #[test]
    fn mirror_cap_str_is_involution_preserves_width_and_reverses_graphemes() {
        let pairs = [
            ("\u{e0b0}", "\u{e0b2}"),
            ("\u{e0b1}", "\u{e0b3}"),
            ("\u{e0b4}", "\u{e0b6}"),
            ("\u{e0b5}", "\u{e0b7}"),
            ("\u{e0b8}", "\u{e0ba}"),
            ("\u{e0b9}", "\u{e0bb}"),
            ("\u{e0bc}", "\u{e0be}"),
            ("\u{e0bd}", "\u{e0bf}"),
            ("\u{e0c0}", "\u{e0c2}"),
            ("\u{e0c1}", "\u{e0c3}"),
            ("\u{e0c4}", "\u{e0c6}"),
            ("\u{e0c5}", "\u{e0c7}"),
            ("\u{e0c8}", "\u{e0ca}"),
            ("\u{e0cc}", "\u{e0ce}"),
            ("\u{e0d2}", "\u{e0d4}"),
            ("▌", "▐"),
            ("(", ")"),
            ("[", "]"),
            ("{", "}"),
            ("<", ">"),
            ("‹", "›"),
            ("«", "»"),
            ("⟨", "⟩"),
            ("◤", "◥"),
            ("◣", "◢"),
            ("/", "\\"),
        ];

        for (left, right) in pairs {
            assert_eq!(mirror_cap_str(left), right, "mirror({left:?})");
            assert_eq!(mirror_cap_str(right), left, "mirror({right:?})");
            assert_eq!(
                display_width_plain(left),
                display_width_plain(right),
                "width mismatch for {left:?} <-> {right:?}"
            );
        }

        // Multi-grapheme reversal & symmetric passthrough
        assert_eq!(mirror_cap_str("[>"), "<]");
        assert_eq!(mirror_cap_str(&mirror_cap_str("[>")), "[>");
        assert_eq!(mirror_cap_str("│"), "│");
        assert_eq!(mirror_cap_str(" (·"), "·) ");
        assert_eq!(
            display_width_plain(" (·"),
            display_width_plain(&mirror_cap_str(" (·"))
        );

        // Multi-codepoint grapheme cluster stays intact while reversing order
        let multi = "[e\u{0301}>";
        let mirrored = mirror_cap_str(multi);
        assert_eq!(mirrored, "<e\u{0301}]");
        assert_eq!(mirror_cap_str(&mirrored), multi);
    }

    #[test]
    fn nerd_font_off_degrades_solid_and_thin_pua_and_strips_unknown_pua() {
        let solid_caps = [
            '\u{e0b0}', '\u{e0b2}', '\u{e0b4}', '\u{e0b6}', '\u{e0b8}', '\u{e0ba}', '\u{e0bc}',
            '\u{e0be}', '\u{e0c0}', '\u{e0c2}', '\u{e0c4}', '\u{e0c6}', '\u{e0c8}', '\u{e0ca}',
            '\u{e0cc}', '\u{e0ce}', '\u{e0d2}', '\u{e0d4}',
        ];
        for ch in solid_caps {
            let s = ch.to_string();
            let with_bg = degrade_cap_for_nerd_font_off(&s, true);
            assert_eq!(with_bg, " ", "solid cap {ch:?} with distinct bg");
            assert!(!has_bmp_pua(&with_bg));

            let without_bg = degrade_cap_for_nerd_font_off(&s, false);
            assert_eq!(without_bg, "", "solid cap {ch:?} without distinct bg");
            assert!(!has_bmp_pua(&without_bg));
        }

        // Thin PUA separators
        assert_eq!(degrade_separator_for_nerd_font_off(" \u{e0b1} "), " │ ");
        assert_eq!(degrade_separator_for_nerd_font_off("\u{e0b3}"), "│");
        for dot in ['\u{e0b5}', '\u{e0b7}', '\u{e0c1}', '\u{e0c3}'] {
            assert_eq!(degrade_separator_for_nerd_font_off(&dot.to_string()), "·");
        }
        assert_eq!(degrade_separator_for_nerd_font_off("\u{e0b9}"), "/");
        assert_eq!(degrade_separator_for_nerd_font_off("\u{e0bb}"), "/");
        assert_eq!(degrade_separator_for_nerd_font_off("\u{e0bd}"), "\\");
        assert_eq!(degrade_separator_for_nerd_font_off("\u{e0bf}"), "\\");

        // Unknown BMP PUA stripped completely
        assert_eq!(degrade_separator_for_nerd_font_off("\u{f135}"), "");
        assert_eq!(degrade_cap_for_nerd_font_off("\u{f135}", true), "");
        assert_eq!(degrade_cap_for_nerd_font_off("[\u{f135}]", false), "[]");

        // Non-PUA Unicode/ASCII/emoji preserved
        assert_eq!(degrade_cap_for_nerd_font_off("▌", false), "▌");
        assert_eq!(degrade_separator_for_nerd_font_off(" | "), " | ");
        assert_eq!(degrade_cap_for_nerd_font_off("🌿", false), "🌿");
    }

    #[test]
    fn resolve_cap_for_slot_integrates_mirror_degradation_and_styles() {
        let bar_bg = ColorSpec::Rgb {
            r: 0x1e,
            g: 0x1e,
            b: 0x2e,
        };
        let pill_bg = ColorSpec::Rgb {
            r: 0x31,
            g: 0x32,
            b: 0x44,
        };
        let fg = ColorSpec::Basic(BasicColor::White);
        let globals = theme_globals(true, Some(bar_bg));
        let pill_style = ResolvedStyle {
            fg: Some(fg),
            bg: Some(pill_bg),
            bold: true,
            dim: true,
        };

        // Nerd Font ON, mirrored: \u{e0b6} -> \u{e0b4} with auto pill-blend
        let on_mirrored = resolve_cap_for_slot("\u{e0b6}", None, &globals, pill_style, true, true)
            .expect("cap should render");
        assert_eq!(
            on_mirrored,
            ResolvedCap::new(
                "\u{e0b4}",
                ResolvedStyle {
                    fg: Some(pill_bg),
                    bg: Some(bar_bg),
                    bold: false,
                    dim: false,
                }
            )
        );

        // Nerd Font OFF, distinct bg: solid PUA cap becomes 1-cell space styled with widget.bg
        let off_pill = resolve_cap_for_slot("\u{e0b6}", None, &globals, pill_style, true, false)
            .expect("pill padding space should render");
        assert_eq!(
            off_pill,
            ResolvedCap::new(
                " ",
                ResolvedStyle {
                    fg: Some(fg),
                    bg: Some(pill_bg),
                    bold: false,
                    dim: false,
                }
            )
        );
        assert!(!has_bmp_pua(&off_pill.text));

        // Nerd Font OFF, transparent widget: solid PUA cap drops to None
        let transparent_widget = ResolvedStyle {
            fg: Some(fg),
            bg: None,
            bold: false,
            dim: false,
        };
        assert_eq!(
            resolve_cap_for_slot("\u{e0b6}", None, &globals, transparent_widget, false, false),
            None
        );

        // Nerd Font OFF, same-bg widget: solid PUA cap drops to None
        let same_bg_widget = ResolvedStyle {
            fg: Some(fg),
            bg: Some(bar_bg),
            bold: false,
            dim: false,
        };
        assert_eq!(
            resolve_cap_for_slot("\u{e0b4}", None, &globals, same_bg_widget, false, false),
            None
        );

        // Nerd Font OFF, unknown PUA cap drops to None even with distinct bg
        assert_eq!(
            resolve_cap_for_slot("\u{f135}", None, &globals, pill_style, false, false),
            None
        );

        // Nerd Font OFF, thin PUA separator maps to │ and keeps explicit fg override
        let override_fg = ColorSpec::Basic(BasicColor::Cyan);
        let thin_off = resolve_cap_for_slot(
            " \u{e0b1} ",
            Some(override_fg),
            &globals,
            pill_style,
            false,
            false,
        )
        .expect("thin separator should render");
        assert_eq!(thin_off.text, " │ ");
        assert_eq!(
            thin_off.style,
            ResolvedStyle {
                fg: Some(override_fg),
                bg: Some(bar_bg),
                bold: false,
                dim: false,
            }
        );
        assert!(!has_bmp_pua(&thin_off.text));

        // Empty / control-only input returns None
        assert_eq!(
            resolve_cap_for_slot("\x1b[31m\x07", None, &globals, pill_style, false, true),
            None
        );
    }

    #[test]
    fn solid_cap_classification_and_inward_cutout_geometry_cover_all_glyphs() {
        let start_inward = [
            '\u{e0b0}', '\u{e0b4}', '\u{e0b8}', '\u{e0bc}', '\u{e0c0}', '\u{e0c4}', '\u{e0c8}',
            '\u{e0cc}', '\u{e0d4}', '▌', '◤', '◣',
        ];
        let end_inward = [
            '\u{e0b2}', '\u{e0b6}', '\u{e0ba}', '\u{e0be}', '\u{e0c2}', '\u{e0c6}', '\u{e0ca}',
            '\u{e0ce}', '\u{e0d2}', '▐', '◥', '◢',
        ];

        for ch in start_inward {
            let s = ch.to_string();
            assert!(is_solid_cap_glyph(ch), "expected solid: {ch:?}");
            assert!(contains_solid_cap_glyph(&s));
            assert!(is_inward_cutout_cap(&s, CapSide::Start));
            assert!(!is_inward_cutout_cap(&s, CapSide::End));
        }

        for ch in end_inward {
            let s = ch.to_string();
            assert!(is_solid_cap_glyph(ch), "expected solid: {ch:?}");
            assert!(contains_solid_cap_glyph(&s));
            assert!(!is_inward_cutout_cap(&s, CapSide::Start));
            assert!(is_inward_cutout_cap(&s, CapSide::End));
        }

        // ANSI-wrapped solid cap still classifies cleanly after sanitization
        assert!(contains_solid_cap_glyph("\x1b[31m\u{e0b0}\x07"));
        assert!(is_inward_cutout_cap("\x1b[31m\u{e0b0}\x07", CapSide::Start));

        // Outline brackets, thin dividers, ASCII, and unknown PUA are NOT solid caps
        for non_solid in [
            '(', ')', '[', ']', '{', '}', '‹', '›', '│', '/', '\\', '\u{e0b1}', '\u{e0b3}',
            '\u{e0b5}', '\u{e0b7}', '\u{e0b9}', '\u{e0bd}', '\u{f135}',
        ] {
            let s = non_solid.to_string();
            assert!(
                !is_solid_cap_glyph(non_solid),
                "unexpected solid: {non_solid:?}"
            );
            assert!(!contains_solid_cap_glyph(&s));
            assert!(!is_inward_cutout_cap(&s, CapSide::Start));
            assert!(!is_inward_cutout_cap(&s, CapSide::End));
        }
    }

    #[test]
    fn thin_divider_for_solid_cap_maps_all_pairs_and_falls_back_to_bar() {
        let mappings = [
            ("\u{e0b0}", "\u{e0b1}"),
            ("\u{e0b2}", "\u{e0b3}"),
            ("\u{e0b4}", "\u{e0b5}"),
            ("\u{e0b6}", "\u{e0b7}"),
            ("\u{e0b8}", "\u{e0b9}"),
            ("\u{e0ba}", "\u{e0bb}"),
            ("\u{e0bc}", "\u{e0bd}"),
            ("\u{e0be}", "\u{e0bf}"),
            ("\u{e0c0}", "\u{e0c1}"),
            ("\u{e0c2}", "\u{e0c3}"),
            ("\u{e0c4}", "\u{e0c5}"),
            ("\u{e0c6}", "\u{e0c7}"),
            // Solid caps without dedicated thin counterparts fall back to "│"
            ("\u{e0c8}", "│"),
            ("\u{e0d2}", "│"),
            ("▌", "│"),
            ("◢", "│"),
            // Non-solid / empty fall back to "│"
            ("(", "│"),
            ("", "│"),
            // ANSI escapes stripped before matching
            ("\x1b[32m\u{e0b8}\x1b[0m", "\u{e0b9}"),
        ];
        for (input, expected) in mappings {
            assert_eq!(
                thin_divider_for_solid_cap(input),
                expected,
                "input={input:?}"
            );
        }
    }

    #[test]
    fn cutout_fg_for_globals_follows_outer_bar_palette_bg_black_chain() {
        let palette_bg = ColorSpec::Rgb {
            r: 0x1e,
            g: 0x1e,
            b: 0x2e,
        };
        let themed = theme_globals(true, Some(palette_bg));
        assert_eq!(cutout_fg_for_globals(&themed), palette_bg);

        // Even when use_theme_bg is false, palette.bg is used for cutout fg
        let transparent_with_palette = theme_globals(false, Some(palette_bg));
        assert_eq!(cutout_fg_for_globals(&transparent_with_palette), palette_bg);

        // Without palette.bg, falls back to BasicColor::Black
        let no_palette_bg = theme_globals(false, None);
        assert_eq!(
            cutout_fg_for_globals(&no_palette_bg),
            ColorSpec::Basic(BasicColor::Black)
        );
        assert_eq!(
            cutout_fg_for_globals(&GlobalConfig::default()),
            ColorSpec::Basic(BasicColor::Black)
        );
    }

    #[test]
    fn resolve_cap_style_for_symbol_and_slot_on_side_handle_cutouts_overrides_mirror_and_nf_off() {
        let bar_bg = ColorSpec::Rgb {
            r: 0x1e,
            g: 0x1e,
            b: 0x2e,
        };
        let pill_bg = ColorSpec::Rgb {
            r: 0x31,
            g: 0x32,
            b: 0x44,
        };
        let widget_fg = ColorSpec::Basic(BasicColor::White);
        let override_fg = ColorSpec::Basic(BasicColor::Cyan);
        let pill_style = ResolvedStyle {
            fg: Some(widget_fg),
            bg: Some(pill_bg),
            bold: true,
            dim: true,
        };

        let transparent_with_palette = theme_globals(false, Some(bar_bg));
        let themed = theme_globals(true, Some(bar_bg));
        let no_palette = GlobalConfig::default();

        // 1. Outward cap (\u{e0b6} on Start, \u{e0b0} on End) pill-blends
        assert_eq!(
            resolve_cap_style_for_symbol(
                "\u{e0b6}",
                CapSide::Start,
                None,
                &transparent_with_palette,
                pill_style,
            ),
            ResolvedStyle {
                fg: Some(pill_bg),
                bg: None,
                bold: false,
                dim: false,
            }
        );
        assert_eq!(
            resolve_cap_style_for_symbol("\u{e0b0}", CapSide::End, None, &themed, pill_style),
            ResolvedStyle {
                fg: Some(pill_bg),
                bg: Some(bar_bg),
                bold: false,
                dim: false,
            }
        );

        // 2. Inward cutout cap (\u{e0b0} on Start, \u{e0b2} on End) inverts on transparent & themed
        for (sym, side) in [("\u{e0b0}", CapSide::Start), ("\u{e0b2}", CapSide::End)] {
            assert_eq!(
                resolve_cap_style_for_symbol(
                    sym,
                    side,
                    None,
                    &transparent_with_palette,
                    pill_style
                ),
                ResolvedStyle {
                    fg: Some(bar_bg),
                    bg: Some(pill_bg),
                    bold: false,
                    dim: false,
                }
            );
            assert_eq!(
                resolve_cap_style_for_symbol(sym, side, None, &themed, pill_style),
                ResolvedStyle {
                    fg: Some(bar_bg),
                    bg: Some(pill_bg),
                    bold: false,
                    dim: false,
                }
            );
            // No palette -> Black cutout fg on widget.bg
            assert_eq!(
                resolve_cap_style_for_symbol(sym, side, None, &no_palette, pill_style),
                ResolvedStyle {
                    fg: Some(ColorSpec::Basic(BasicColor::Black)),
                    bg: Some(pill_bg),
                    bold: false,
                    dim: false,
                }
            );
            // Explicit cap fg override renders on widget.bg for cutouts
            assert_eq!(
                resolve_cap_style_for_symbol(sym, side, Some(override_fg), &themed, pill_style),
                ResolvedStyle {
                    fg: Some(override_fg),
                    bg: Some(pill_bg),
                    bold: false,
                    dim: false,
                }
            );
        }

        // 3. Explicit override on outward cap renders on outer_bar_bg
        assert_eq!(
            resolve_cap_style_for_symbol(
                "\u{e0b6}",
                CapSide::Start,
                Some(override_fg),
                &themed,
                pill_style,
            ),
            ResolvedStyle {
                fg: Some(override_fg),
                bg: Some(bar_bg),
                bold: false,
                dim: false,
            }
        );

        // 4. Transparent or same-bg widget falls back to widget.fg on outer_bar_bg (never invisible)
        let same_bg = ResolvedStyle {
            fg: Some(widget_fg),
            bg: Some(bar_bg),
            bold: true,
            dim: true,
        };
        assert_eq!(
            resolve_cap_style_for_symbol("\u{e0b0}", CapSide::Start, None, &themed, same_bg),
            ResolvedStyle {
                fg: Some(widget_fg),
                bg: Some(bar_bg),
                bold: false,
                dim: true,
            }
        );

        // 5. Post-mirror cutout evaluation in resolve_cap_for_slot_on_side:
        //    Ribbon has \u{e0b0} on Start (inward) and \u{e0b0} on End (outward).
        //    On mirrored right half, raw End cap \u{e0b0} becomes leading Start cap \u{e0b2} (outward!),
        //    and raw Start cap \u{e0b0} becomes trailing End cap \u{e0b2} (inward cutout!).
        let mirrored_start = resolve_cap_for_slot_on_side(
            "\u{e0b0}",
            CapSide::Start,
            None,
            &themed,
            pill_style,
            true,
            true,
        )
        .expect("mirrored start cap");
        assert_eq!(mirrored_start.text, "\u{e0b2}");
        assert_eq!(
            mirrored_start.style,
            ResolvedStyle {
                fg: Some(pill_bg),
                bg: Some(bar_bg),
                bold: false,
                dim: false,
            }
        );

        let mirrored_end = resolve_cap_for_slot_on_side(
            "\u{e0b0}",
            CapSide::End,
            None,
            &themed,
            pill_style,
            true,
            true,
        )
        .expect("mirrored end cap");
        assert_eq!(mirrored_end.text, "\u{e0b2}");
        assert_eq!(
            mirrored_end.style,
            ResolvedStyle {
                fg: Some(bar_bg),
                bg: Some(pill_bg),
                bold: false,
                dim: false,
            }
        );

        // 6. Nerd Font Off on inward cutout PUA cap -> 1-cell widget.bg space (distinct bg) or None (same/no bg)
        let cutout_off = resolve_cap_for_slot_on_side(
            "\u{e0b0}",
            CapSide::Start,
            None,
            &themed,
            pill_style,
            false,
            false,
        )
        .expect("inward PUA cap degrades to 1-cell space");
        assert_eq!(
            cutout_off,
            ResolvedCap::new(
                " ",
                ResolvedStyle {
                    fg: Some(widget_fg),
                    bg: Some(pill_bg),
                    bold: false,
                    dim: false,
                }
            )
        );
        assert!(!has_bmp_pua(&cutout_off.text));

        assert_eq!(
            resolve_cap_for_slot_on_side(
                "\u{e0b0}",
                CapSide::Start,
                None,
                &themed,
                same_bg,
                false,
                false,
            ),
            None
        );

        // Non-PUA inward cutout ("▌" on Start) survives Nerd Font Off with inverted cutout style
        let half_block_off = resolve_cap_for_slot_on_side(
            "▌",
            CapSide::Start,
            None,
            &themed,
            pill_style,
            false,
            false,
        )
        .expect("non-PUA half-block survives NF off");
        assert_eq!(
            half_block_off,
            ResolvedCap::new(
                "▌",
                ResolvedStyle {
                    fg: Some(bar_bg),
                    bg: Some(pill_bg),
                    bold: false,
                    dim: false,
                }
            )
        );
    }

    #[test]
    fn resolve_chained_boundary_handles_distinct_bg_mirror_equal_bg_and_nerd_font_off() {
        let surface = ColorSpec::Rgb {
            r: 0x31,
            g: 0x32,
            b: 0x44,
        };
        let surface_alt = ColorSpec::Rgb {
            r: 0x45,
            g: 0x47,
            b: 0x5a,
        };
        let sep_fg = ColorSpec::Basic(BasicColor::BrightBlack);
        let left_fg = ColorSpec::Basic(BasicColor::White);
        let left_style = ResolvedStyle {
            fg: Some(left_fg),
            bg: Some(surface),
            bold: true,
            dim: true,
        };

        let mut globals = GlobalConfig {
            palette: Some(ThemePalette {
                separator: Some(sep_fg),
                ..ThemePalette::default()
            }),
            ..GlobalConfig::default()
        };

        // Distinct bg, right-pointing solid U+E0B0: fg = left_bg, bg = right_bg
        let right_arrow = resolve_chained_boundary(
            "\u{e0b0}",
            left_style,
            Some(surface_alt),
            &globals,
            false,
            true,
        )
        .expect("right-pointing chained boundary");
        assert_eq!(
            right_arrow,
            ResolvedCap::new(
                "\u{e0b0}",
                ResolvedStyle {
                    fg: Some(surface),
                    bg: Some(surface_alt),
                    bold: false,
                    dim: false,
                }
            )
        );

        // Distinct bg, mirrored U+E0B0 -> U+E0B2 (left-pointing): inverted fg = right_bg, bg = left_bg
        let mirrored_arrow = resolve_chained_boundary(
            "\u{e0b0}",
            left_style,
            Some(surface_alt),
            &globals,
            true,
            true,
        )
        .expect("mirrored left-pointing chained boundary");
        assert_eq!(
            mirrored_arrow,
            ResolvedCap::new(
                "\u{e0b2}",
                ResolvedStyle {
                    fg: Some(surface_alt),
                    bg: Some(surface),
                    bold: false,
                    dim: false,
                }
            )
        );

        // Distinct bg under Nerd Font Off: solid PUA degrades to None (clean adjacent blocks)
        assert_eq!(
            resolve_chained_boundary(
                "\u{e0b0}",
                left_style,
                Some(surface_alt),
                &globals,
                false,
                false,
            ),
            None
        );

        // Distinct bg under Nerd Font Off: non-PUA solid half-block survives with directional styling
        let half_block =
            resolve_chained_boundary("▐", left_style, Some(surface_alt), &globals, false, false)
                .expect("non-PUA half-block survives NF off");
        assert_eq!(
            half_block,
            ResolvedCap::new(
                "▐",
                ResolvedStyle {
                    fg: Some(surface_alt),
                    bg: Some(surface),
                    bold: false,
                    dim: false,
                }
            )
        );

        // Equal bg: thin divider U+E0B1 (or U+E0B3 mirrored) styled with palette.separator on left_bg
        let equal_nf_on =
            resolve_chained_boundary("\u{e0b0}", left_style, Some(surface), &globals, false, true)
                .expect("equal-bg thin divider");
        assert_eq!(
            equal_nf_on,
            ResolvedCap::new(
                "\u{e0b1}",
                ResolvedStyle {
                    fg: Some(sep_fg),
                    bg: Some(surface),
                    bold: false,
                    dim: false,
                }
            )
        );
        let equal_mirrored =
            resolve_chained_boundary("\u{e0b0}", left_style, Some(surface), &globals, true, true)
                .expect("mirrored equal-bg thin divider");
        assert_eq!(equal_mirrored.text, "\u{e0b3}");
        assert_eq!(equal_mirrored.style.bg, Some(surface));

        // Equal bg under Nerd Font Off: PUA-free thin divider ("│") with fallback to left_style.fg
        globals.palette = None;
        let equal_nf_off = resolve_chained_boundary(
            "\u{e0b0}",
            left_style,
            Some(surface),
            &globals,
            false,
            false,
        )
        .expect("equal-bg NF off divider");
        assert_eq!(
            equal_nf_off,
            ResolvedCap::new(
                "│",
                ResolvedStyle {
                    fg: Some(left_fg),
                    bg: Some(surface),
                    bold: false,
                    dim: false,
                }
            )
        );
        assert!(!has_bmp_pua(&equal_nf_off.text));
    }
}
