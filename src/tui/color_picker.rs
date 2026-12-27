//! Pure color math, WCAG 2.1 contrast engine, 3-tab Visual Color Picker state machine, and
//! Option A rounded modal renderer with hit-testing.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

use crate::config::{BasicColor, ColorSpec, Config, ThemePalette};
use crate::render::color::{ResolvedColorLevel, ansi256_to_rgb, downsample_color, rgb_to_ansi256};
use crate::render::{display_width_plain, truncate_to_width};
use crate::tui::app::{GlobalColorSlot, WorkbenchApp};
use crate::tui::inspector::{BASIC_COLORS, ColorSlot};
use crate::tui::render_bridge::color_spec_to_ratatui;
use crate::tui::style::{action_pill_span, rounded_block, soft_pill_spans, soft_pill_width};

/// Assumed dark terminal background (`#1e1e2e`) used for WCAG contrast fallback when editing a
/// foreground slot with no explicit, global, or theme background color.
pub const ASSUMED_DARK_BG_RGB: (u8, u8, u8) = (0x1e, 0x1e, 0x2e);

/// Assumed light terminal foreground (`#cdd6f4`) used for WCAG contrast fallback when editing a
/// background slot with no explicit, global, or theme foreground color.
pub const ASSUMED_LIGHT_FG_RGB: (u8, u8, u8) = (0xcd, 0xd6, 0xf4);

/// Default coarse HSL step size (`±5°` Hue, `±5%` Saturation/Lightness).
pub const HSL_COARSE_STEP: f32 = 5.0;

/// Fine HSL step size (`±1°` Hue, `±1%` Saturation/Lightness) when `Shift` is held.
pub const HSL_FINE_STEP: f32 = 1.0;

/// Maps a [`BasicColor`] to its canonical `(r, g, b)` triplet matching `render::color::BASIC16_PALETTE`.
#[must_use]
pub const fn basic_color_to_rgb(color: BasicColor) -> (u8, u8, u8) {
    match color {
        BasicColor::Black => (0, 0, 0),
        BasicColor::Red => (128, 0, 0),
        BasicColor::Green => (0, 128, 0),
        BasicColor::Yellow => (128, 128, 0),
        BasicColor::Blue => (0, 0, 128),
        BasicColor::Magenta => (128, 0, 128),
        BasicColor::Cyan => (0, 128, 128),
        BasicColor::White => (192, 192, 192),
        BasicColor::BrightBlack => (128, 128, 128),
        BasicColor::BrightRed => (255, 0, 0),
        BasicColor::BrightGreen => (0, 255, 0),
        BasicColor::BrightYellow => (255, 255, 0),
        BasicColor::BrightBlue => (0, 0, 255),
        BasicColor::BrightMagenta => (255, 0, 255),
        BasicColor::BrightCyan => (0, 255, 255),
        BasicColor::BrightWhite => (255, 255, 255),
    }
}

/// Maps a [`BasicColor`] to its system xterm-256 palette index (`0..=15`).
#[must_use]
pub const fn basic_color_to_ansi256(color: BasicColor) -> u8 {
    match color {
        BasicColor::Black => 0,
        BasicColor::Red => 1,
        BasicColor::Green => 2,
        BasicColor::Yellow => 3,
        BasicColor::Blue => 4,
        BasicColor::Magenta => 5,
        BasicColor::Cyan => 6,
        BasicColor::White => 7,
        BasicColor::BrightBlack => 8,
        BasicColor::BrightRed => 9,
        BasicColor::BrightGreen => 10,
        BasicColor::BrightYellow => 11,
        BasicColor::BrightBlue => 12,
        BasicColor::BrightMagenta => 13,
        BasicColor::BrightCyan => 14,
        BasicColor::BrightWhite => 15,
    }
}

/// Human-readable PascalCase display name for a [`BasicColor`].
#[must_use]
pub const fn basic_color_display_name(color: BasicColor) -> &'static str {
    match color {
        BasicColor::Black => "Black",
        BasicColor::Red => "Red",
        BasicColor::Green => "Green",
        BasicColor::Yellow => "Yellow",
        BasicColor::Blue => "Blue",
        BasicColor::Magenta => "Magenta",
        BasicColor::Cyan => "Cyan",
        BasicColor::White => "White",
        BasicColor::BrightBlack => "BrightBlack",
        BasicColor::BrightRed => "BrightRed",
        BasicColor::BrightGreen => "BrightGreen",
        BasicColor::BrightYellow => "BrightYellow",
        BasicColor::BrightBlue => "BrightBlue",
        BasicColor::BrightMagenta => "BrightMagenta",
        BasicColor::BrightCyan => "BrightCyan",
        BasicColor::BrightWhite => "BrightWhite",
    }
}

/// Converts any [`ColorSpec`] into its canonical 24-bit `(r, g, b)` representation.
#[must_use]
pub const fn color_spec_to_rgb(color: ColorSpec) -> (u8, u8, u8) {
    match color {
        ColorSpec::Basic(basic) => basic_color_to_rgb(basic),
        ColorSpec::Ansi256(index) => ansi256_to_rgb(index),
        ColorSpec::Rgb { r, g, b } => (r, g, b),
    }
}

/// Converts 8-bit sRGB `(r, g, b)` to `(h, s, l)` where `h` is in `[0.0, 360.0)` and `s`, `l`
/// are percentages in `[0.0, 100.0]`.
#[must_use]
pub fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = f32::from(r) / 255.0;
    let gf = f32::from(g) / 255.0;
    let bf = f32::from(b) / 255.0;

    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let delta = max - min;
    let l = (max + min) * 0.5;

    if r == g && g == b {
        return (0.0, 0.0, (l * 100.0).clamp(0.0, 100.0));
    }

    let denom = 1.0 - (2.0 * l - 1.0).abs();
    let s = if denom > 0.0 { delta / denom } else { 0.0 };

    let raw_h = if r >= g && r >= b {
        60.0 * (((gf - bf) / delta).rem_euclid(6.0))
    } else if g >= r && g >= b {
        60.0 * (((bf - rf) / delta) + 2.0)
    } else {
        60.0 * (((rf - gf) / delta) + 4.0)
    };

    let mut h = raw_h.rem_euclid(360.0);
    if h >= 360.0 {
        h = 0.0;
    }

    (
        h,
        (s * 100.0).clamp(0.0, 100.0),
        (l * 100.0).clamp(0.0, 100.0),
    )
}

/// Converts `(h, s, l)` (`h` in degrees, `s` and `l` in `0.0..=100.0`) to 8-bit sRGB `(r, g, b)`.
#[must_use]
pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let mut hue = h.rem_euclid(360.0);
    if hue >= 360.0 {
        hue = 0.0;
    }
    let sat = s.clamp(0.0, 100.0) / 100.0;
    let light = l.clamp(0.0, 100.0) / 100.0;

    let c = (1.0 - (2.0 * light - 1.0).abs()) * sat;
    let hp = hue / 60.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());

    let (r1, g1, b1) = if hp < 1.0 {
        (c, x, 0.0)
    } else if hp < 2.0 {
        (x, c, 0.0)
    } else if hp < 3.0 {
        (0.0, c, x)
    } else if hp < 4.0 {
        (0.0, x, c)
    } else if hp < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };

    let m = light - c * 0.5;
    let to_u8 = |v: f32| -> u8 { ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8 };
    (to_u8(r1), to_u8(g1), to_u8(b1))
}

fn srgb_channel_to_linear(channel: u8) -> f32 {
    let c = f32::from(channel) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Computes WCAG 2.1 relative luminance (`0.0..=1.0`) for an 8-bit sRGB color.
#[must_use]
pub fn relative_luminance(rgb: (u8, u8, u8)) -> f32 {
    let r = srgb_channel_to_linear(rgb.0);
    let g = srgb_channel_to_linear(rgb.1);
    let b = srgb_channel_to_linear(rgb.2);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Computes the WCAG 2.1 contrast ratio (`1.0..=21.0`) between two sRGB colors.
#[must_use]
pub fn contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (lighter, darker) = if la >= lb { (la, lb) } else { (lb, la) };
    (lighter + 0.05) / (darker + 0.05)
}

/// WCAG 2.1 contrast conformance grade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContrastGrade {
    /// Enhanced contrast (`>= 7.0:1`).
    Aaa,
    /// Minimum normal-text contrast (`>= 4.5:1`).
    Aa,
    /// Large-text contrast (`>= 3.0:1`).
    Large,
    /// Below WCAG AA large-text threshold (`< 3.0:1`).
    Low,
}

impl ContrastGrade {
    /// Classifies a WCAG 2.1 contrast ratio into its conformance grade.
    #[must_use]
    pub fn from_ratio(ratio: f32) -> Self {
        if ratio >= 7.0 {
            Self::Aaa
        } else if ratio >= 4.5 {
            Self::Aa
        } else if ratio >= 3.0 {
            Self::Large
        } else {
            Self::Low
        }
    }

    /// Compact badge label for this grade (`"AAA"`, `"AA"`, `"LG"`, or `"LOW"`).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Aaa => "AAA",
            Self::Aa => "AA",
            Self::Large => "LG",
            Self::Low => "LOW",
        }
    }
}

/// Provenance of the opposite reference color used in WCAG contrast calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContrastSource {
    /// Explicit widget or global background color.
    ExplicitBg,
    /// Explicit widget or global foreground color.
    ExplicitFg,
    /// Active theme palette's opposite token (`bg` or `fg`).
    ThemePalette,
    /// Fallback assumed dark terminal background (`#1e1e2e`).
    AssumedDark,
    /// Fallback assumed light terminal foreground (`#cdd6f4`).
    AssumedLight,
}

impl ContrastSource {
    /// Compact provenance label rendered beside the WCAG contrast badge.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ExplicitBg => "vs bg",
            Self::ExplicitFg => "vs fg",
            Self::ThemePalette => "vs theme",
            Self::AssumedDark => "vs ~dark",
            Self::AssumedLight => "vs ~light",
        }
    }
}

/// Complete WCAG 2.1 contrast readout for a staged color.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContrastReadout {
    /// Contrast ratio in `[1.0, 21.0]`.
    pub ratio: f32,
    /// Conformance grade (`AAA`, `AA`, `LG`, or `LOW`).
    pub grade: ContrastGrade,
    /// Provenance of `reference_rgb`.
    pub source: ContrastSource,
    /// Resolved opposite reference color in 24-bit sRGB.
    pub reference_rgb: (u8, u8, u8),
}

/// Resolves the opposite reference color for WCAG contrast calculation by cascading:
/// `explicit_opposite -> global_opposite -> theme_opposite -> assumed dark/light baseline`.
#[must_use]
pub fn resolve_reference_color(
    editing_bg: bool,
    explicit_opposite: Option<ColorSpec>,
    global_opposite: Option<ColorSpec>,
    theme_opposite: Option<ColorSpec>,
) -> ((u8, u8, u8), ContrastSource) {
    if let Some(color) = explicit_opposite.or(global_opposite) {
        let source = if editing_bg {
            ContrastSource::ExplicitFg
        } else {
            ContrastSource::ExplicitBg
        };
        return (color_spec_to_rgb(color), source);
    }

    if let Some(color) = theme_opposite {
        return (color_spec_to_rgb(color), ContrastSource::ThemePalette);
    }

    if editing_bg {
        (ASSUMED_LIGHT_FG_RGB, ContrastSource::AssumedLight)
    } else {
        (ASSUMED_DARK_BG_RGB, ContrastSource::AssumedDark)
    }
}

/// Evaluates WCAG 2.1 contrast for `staged` against the cascaded opposite reference color.
#[must_use]
pub fn evaluate_contrast(
    staged: ColorSpec,
    editing_bg: bool,
    explicit_opposite: Option<ColorSpec>,
    global_opposite: Option<ColorSpec>,
    theme_opposite: Option<ColorSpec>,
) -> ContrastReadout {
    let staged_rgb = color_spec_to_rgb(staged);
    let (reference_rgb, source) = resolve_reference_color(
        editing_bg,
        explicit_opposite,
        global_opposite,
        theme_opposite,
    );
    let ratio = contrast_ratio(staged_rgb, reference_rgb);
    let grade = ContrastGrade::from_ratio(ratio);
    ContrastReadout {
        ratio,
        grade,
        source,
        reference_rgb,
    }
}

/// Parses a `#RRGGBB` or `RRGGBB` quick-hex string (trimming surrounding whitespace) into
/// [`ColorSpec::Rgb`].
///
/// # Errors
///
/// Returns a human-readable validation message if the input is not exactly 6 ASCII hex digits
/// (with an optional leading `#`).
pub fn parse_quick_hex(raw: &str) -> Result<ColorSpec, String> {
    let trimmed = raw.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Expected #RRGGBB (6 hex digits)".to_owned());
    }
    let r = u8::from_str_radix(&hex[0..2], 16)
        .map_err(|_| "Expected #RRGGBB (6 hex digits)".to_owned())?;
    let g = u8::from_str_radix(&hex[2..4], 16)
        .map_err(|_| "Expected #RRGGBB (6 hex digits)".to_owned())?;
    let b = u8::from_str_radix(&hex[4..6], 16)
        .map_err(|_| "Expected #RRGGBB (6 hex digits)".to_owned())?;
    Ok(ColorSpec::Rgb { r, g, b })
}

/// Formats an optional [`ColorSpec`] into a compact human-readable label
/// (e.g., `"Inherit"`, `"BrightCyan"`, `"ANSI 196"`, or `"#89b4fa"`).
#[must_use]
pub fn format_color_spec_label(color: Option<ColorSpec>) -> String {
    match color {
        None => "Inherit".to_owned(),
        Some(ColorSpec::Basic(basic)) => basic_color_display_name(basic).to_owned(),
        Some(ColorSpec::Ansi256(index)) => format!("ANSI {index}"),
        Some(ColorSpec::Rgb { r, g, b }) => format!("#{r:02x}{g:02x}{b:02x}"),
    }
}

/// Formats a compact downsampling notice for `staged` under `level`, or `None` when the color
/// renders at full fidelity.
#[must_use]
pub fn downsampling_notice(staged: Option<ColorSpec>, level: ResolvedColorLevel) -> Option<String> {
    match level {
        ResolvedColorLevel::None => Some("NO_COLOR active".to_owned()),
        ResolvedColorLevel::Truecolor => None,
        ResolvedColorLevel::Ansi256 | ResolvedColorLevel::Basic16 => {
            let color = staged?;
            let downsampled = downsample_color(color, level)?;
            if downsampled == color {
                return None;
            }
            match downsampled {
                ColorSpec::Basic(basic) => {
                    Some(format!("↓ Basic16: {}", basic_color_display_name(basic)))
                }
                ColorSpec::Ansi256(index) => Some(format!("↓ 256: {index}")),
                ColorSpec::Rgb { .. } => None,
            }
        }
    }
}

/// Active tab inside the 3-tab Visual Color Picker modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ColorPickerTab {
    /// Theme palette tokens, Basic 16 ANSI colors, and curated quick accents.
    #[default]
    Swatches,
    /// Full xterm-256 grid (`System 0..=15`, `6×36` cube `16..=231`, `Grayscale 232..=255`).
    Grid256,
    /// 24-bit Truecolor `S×L` canvas, Hue bar, and `#RRGGBB` hex readout.
    Truecolor,
}

impl ColorPickerTab {
    /// All three picker tabs in display order.
    pub const ALL: [Self; 3] = [Self::Swatches, Self::Grid256, Self::Truecolor];

    /// Standard tab label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Swatches => "Swatches",
            Self::Grid256 => "256 Grid",
            Self::Truecolor => "Truecolor",
        }
    }

    /// Compact tab label used on tight viewports (`40x12`).
    #[must_use]
    pub const fn compact_label(self) -> &'static str {
        match self {
            Self::Swatches => "Swatches",
            Self::Grid256 => "256",
            Self::Truecolor => "RGB",
        }
    }

    /// Advances to the next tab, wrapping around.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Swatches => Self::Grid256,
            Self::Grid256 => Self::Truecolor,
            Self::Truecolor => Self::Swatches,
        }
    }

    /// Moves to the previous tab, wrapping around.
    #[must_use]
    pub const fn prev(self) -> Self {
        match self {
            Self::Swatches => Self::Truecolor,
            Self::Grid256 => Self::Swatches,
            Self::Truecolor => Self::Grid256,
        }
    }
}

/// Target color slot currently being edited by the Visual Color Picker modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorPickerTarget {
    /// Widget color slot in the Property Inspector (`fg`, `bg`, or `OptionKind::Color`).
    Inspector {
        /// Target widget color slot.
        slot: ColorSlot,
        /// Human-readable modal header title (e.g., `"Model · Foreground"`).
        title: String,
    },
    /// Global color slot in the Settings window (`globals.fg` or `globals.bg`).
    Settings {
        /// Target global color slot.
        slot: GlobalColorSlot,
        /// Human-readable modal header title (e.g., `"Global Foreground"`).
        title: String,
    },
}

impl ColorPickerTarget {
    /// Returns `true` when this target edits a background color slot (`WidgetBg` or `GlobalBg`).
    #[must_use]
    pub const fn is_bg(&self) -> bool {
        matches!(
            self,
            Self::Inspector {
                slot: ColorSlot::Bg,
                ..
            } | Self::Settings {
                slot: GlobalColorSlot::Bg,
                ..
            }
        )
    }

    /// Returns the human-readable title for this target.
    #[must_use]
    pub fn title(&self) -> &str {
        match self {
            Self::Inspector { title, .. } | Self::Settings { title, .. } => title.as_str(),
        }
    }
}

/// Single selectable swatch entry inside the `Swatches` tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwatchItem {
    /// Human-readable label shown for this swatch.
    pub label: String,
    /// Concrete [`ColorSpec`] applied when selected.
    pub color: ColorSpec,
}

/// Named horizontal band of swatches inside the `Swatches` tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwatchGroup {
    /// Section heading for this group.
    pub title: &'static str,
    /// Ordered swatch items in this row.
    pub items: Vec<SwatchItem>,
}

/// Curated quick-accent truecolor swatches exposed in the `Swatches` tab.
const CURATED_ACCENTS: [(&str, (u8, u8, u8)); 8] = [
    ("Blue", (0x89, 0xb4, 0xfa)),
    ("Lavender", (0xb4, 0xbe, 0xfe)),
    ("Green", (0xa6, 0xe3, 0xa1)),
    ("Teal", (0x94, 0xe2, 0xd5)),
    ("Yellow", (0xf9, 0xe2, 0xaf)),
    ("Peach", (0xfa, 0xb3, 0x87)),
    ("Red", (0xf3, 0x8b, 0xa8)),
    ("Mauve", (0xcb, 0xa6, 0xf7)),
];

/// Builds the ordered [`SwatchGroup`] sections for the `Swatches` tab.
#[must_use]
pub fn build_swatch_groups(palette: Option<&ThemePalette>) -> Vec<SwatchGroup> {
    let mut groups = Vec::with_capacity(4);

    if let Some(pal) = palette {
        let mut items = Vec::new();
        let core_tokens: [(&str, Option<ColorSpec>); 8] = [
            ("Fg", pal.fg),
            ("Bg", pal.bg),
            ("Muted", pal.muted),
            ("Sep", pal.separator),
            ("Info", pal.info),
            ("Success", pal.success),
            ("Warning", pal.warning),
            ("Critical", pal.critical),
        ];
        for (label, maybe_color) in core_tokens {
            if let Some(color) = maybe_color {
                items.push(SwatchItem {
                    label: label.to_owned(),
                    color,
                });
            }
        }
        if !items.is_empty() {
            groups.push(SwatchGroup {
                title: "Active Theme Palette",
                items,
            });
        }
    }

    groups.push(SwatchGroup {
        title: "Basic 16 Standard",
        items: BASIC_COLORS[..8]
            .iter()
            .map(|&basic| SwatchItem {
                label: basic_color_display_name(basic).to_owned(),
                color: ColorSpec::Basic(basic),
            })
            .collect(),
    });

    groups.push(SwatchGroup {
        title: "Basic 16 Bright",
        items: BASIC_COLORS[8..]
            .iter()
            .map(|&basic| SwatchItem {
                label: basic_color_display_name(basic).to_owned(),
                color: ColorSpec::Basic(basic),
            })
            .collect(),
    });

    groups.push(SwatchGroup {
        title: "Curated Quick Accents",
        items: CURATED_ACCENTS
            .iter()
            .map(|&(label, (r, g, b))| SwatchItem {
                label: label.to_owned(),
                color: ColorSpec::Rgb { r, g, b },
            })
            .collect(),
    });

    groups
}

/// 2D coordinate representation of an xterm-256 palette cell across the three stacked bands:
/// System (`0..=15`), `6×36` Color Cube (`16..=231`), and Grayscale (`232..=255`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Grid256Row {
    /// System ANSI color band (`0..=15`).
    System(u8),
    /// `6×36` Color Cube band (`row` = green `0..=5`, `col` = `r * 6 + b` in `0..=35`).
    Cube {
        /// Green slice row (`0..=5`).
        row: u8,
        /// Horizontal column (`r * 6 + b` in `0..=35`).
        col: u8,
    },
    /// Grayscale ramp band (`0..=23`, corresponding to indices `232..=255`).
    Grayscale(u8),
}

/// Maps a [`Grid256Row`] 2D coordinate to its exact xterm-256 index (`0..=255`).
///
/// Cube formula: `r = col / 6`, `b = col % 6`, `g = row`, `idx = 16 + 36 * r + 6 * g + b`.
#[must_use]
pub const fn grid256_index(row_kind: Grid256Row) -> u8 {
    match row_kind {
        Grid256Row::System(col) => {
            if col > 15 {
                15
            } else {
                col
            }
        }
        Grid256Row::Cube { row, col } => {
            let g = if row > 5 { 5 } else { row };
            let c = if col > 35 { 35 } else { col };
            let r = c / 6;
            let b = c % 6;
            16 + 36 * r + 6 * g + b
        }
        Grid256Row::Grayscale(col) => {
            let c = if col > 23 { 23 } else { col };
            232 + c
        }
    }
}

/// Maps an xterm-256 index (`0..=255`) to its exact [`Grid256Row`] 2D coordinate.
#[must_use]
pub const fn grid256_from_index(idx: u8) -> Grid256Row {
    if idx < 16 {
        Grid256Row::System(idx)
    } else if idx < 232 {
        let offset = idx - 16;
        let r = offset / 36;
        let g = (offset % 36) / 6;
        let b = offset % 6;
        Grid256Row::Cube {
            row: g,
            col: r * 6 + b,
        }
    } else {
        Grid256Row::Grayscale(idx - 232)
    }
}

/// Alias for [`grid256_from_index`] returning the 2D band coordinates of an xterm-256 index.
#[must_use]
pub const fn grid256_coords(idx: u8) -> Grid256Row {
    grid256_from_index(idx)
}

/// Active keyboard focus sub-control inside the `Truecolor` tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TruecolorFocus {
    /// 2D Saturation × Lightness canvas.
    #[default]
    CanvasSL,
    /// 1D Hue slider bar (`0°..360°`).
    HueSlider,
}

impl TruecolorFocus {
    /// Toggles focus between the `S×L` canvas and the Hue slider.
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::CanvasSL => Self::HueSlider,
            Self::HueSlider => Self::CanvasSL,
        }
    }
}

/// Clickable geometry rectangles populated on every [`render_color_picker_modal`] frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorPickerLayoutRects {
    /// Outer bounding rectangle of the rendered Color Picker modal.
    pub window_rect: Rect,
    /// Hit rectangle for the top-right `( × Close )` pill on the modal border.
    pub close_button_rect: Rect,
    /// Hit rectangles for the three tab pills (`Swatches`, `256 Grid`, `Truecolor`).
    pub tab_rects: [(ColorPickerTab, Rect); 3],
    /// Hit rectangles for visible `Swatches` chips `(group_idx, item_idx, Rect)`.
    pub swatch_rects: Vec<(usize, usize, Rect)>,
    /// Hit rectangles for visible `256 Grid` cells `(ansi256_index, Rect)`.
    pub grid_cell_rects: Vec<(u8, Rect)>,
    /// Hit rectangle for the `Truecolor` 2D half-block (`▀`) Saturation × Lightness canvas.
    pub sl_canvas_rect: Rect,
    /// Hit rectangle for the `Truecolor` 1-row rainbow Hue slider bar.
    pub hue_slider_rect: Rect,
    /// Hit rectangle for the footer `( # Hex )` quick-hex trigger pill.
    pub hex_trigger_rect: Rect,
    /// Hit rectangle for the footer `( ✓ Apply )` pill.
    pub apply_rect: Rect,
    /// Hit rectangle for the footer `( ○ Inherit )` pill.
    pub inherit_rect: Rect,
    /// Hit rectangle for the footer `( × Cancel )` pill.
    pub cancel_rect: Rect,
}

impl Default for ColorPickerLayoutRects {
    fn default() -> Self {
        Self {
            window_rect: Rect::default(),
            close_button_rect: Rect::default(),
            tab_rects: [
                (ColorPickerTab::Swatches, Rect::default()),
                (ColorPickerTab::Grid256, Rect::default()),
                (ColorPickerTab::Truecolor, Rect::default()),
            ],
            swatch_rects: Vec::new(),
            grid_cell_rects: Vec::new(),
            sl_canvas_rect: Rect::default(),
            hue_slider_rect: Rect::default(),
            hex_trigger_rect: Rect::default(),
            apply_rect: Rect::default(),
            inherit_rect: Rect::default(),
            cancel_rect: Rect::default(),
        }
    }
}

impl ColorPickerLayoutRects {
    /// Resets all hit rectangles before a new render pass.
    pub fn clear(&mut self) {
        self.window_rect = Rect::default();
        self.close_button_rect = Rect::default();
        self.tab_rects = [
            (ColorPickerTab::Swatches, Rect::default()),
            (ColorPickerTab::Grid256, Rect::default()),
            (ColorPickerTab::Truecolor, Rect::default()),
        ];
        self.swatch_rects.clear();
        self.grid_cell_rects.clear();
        self.sl_canvas_rect = Rect::default();
        self.hue_slider_rect = Rect::default();
        self.hex_trigger_rect = Rect::default();
        self.apply_rect = Rect::default();
        self.inherit_rect = Rect::default();
        self.cancel_rect = Rect::default();
    }
}

/// Pure, deterministic state machine for the 3-tab Visual Color Picker modal.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct ColorPickerState {
    /// Whether the Visual Color Picker modal is currently open.
    pub open: bool,
    /// Target color slot being edited, if open.
    pub target: Option<ColorPickerTarget>,
    /// Currently active picker tab (`Swatches`, `Grid256`, or `Truecolor`).
    pub active_tab: ColorPickerTab,
    /// Original color snapshot captured on [`Self::open`] for clean `Esc` / `Cancel` revert.
    pub original_color: Option<ColorSpec>,
    /// Currently staged color driving non-destructive live preview.
    pub staged_color: Option<ColorSpec>,
    /// Ephemeral staged [`Config`] preview driving `[4] Live Preview` without dirtying `app.config`.
    pub staged_preview: Option<Config>,
    /// Clickable geometry rectangles from the most recent frame draw.
    pub layout_rects: ColorPickerLayoutRects,
    /// Ordered swatch groups shown in the `Swatches` tab.
    pub swatch_groups: Vec<SwatchGroup>,
    /// Focused swatch group index in [`Self::swatch_groups`].
    pub swatch_group_idx: usize,
    /// Focused swatch item index within the focused group.
    pub swatch_item_idx: usize,
    /// Focused xterm-256 palette index (`0..=255`) in the `Grid256` tab.
    pub grid_cursor: u8,
    /// Canonical 24-bit RGB shadow preserving exact bytes until HSL is explicitly modified.
    pub truecolor_rgb: (u8, u8, u8),
    /// Current `(h, s, l)` coordinates (`h in [0.0, 360.0)`, `s, l in [0.0, 100.0]`).
    pub hsl: (f32, f32, f32),
    /// Tracks whether `hsl` has been explicitly adjusted since loading `truecolor_rgb`.
    pub hsl_dirty: bool,
    /// Focused control inside the `Truecolor` tab (`CanvasSL` or `HueSlider`).
    pub truecolor_focus: TruecolorFocus,
    /// Whether inline `#RRGGBB` quick-hex capture is active in the modal footer.
    pub hex_input_active: bool,
    /// Current text buffer for inline `#RRGGBB` quick-hex capture.
    pub hex_buffer: String,
    /// Inline validation error produced by the last invalid `#RRGGBB` commit attempt.
    pub hex_error: Option<String>,
}

impl Default for ColorPickerState {
    fn default() -> Self {
        let default_rgb = (0x89, 0xb4, 0xfa);
        Self {
            open: false,
            target: None,
            active_tab: ColorPickerTab::Swatches,
            original_color: None,
            staged_color: None,
            staged_preview: None,
            layout_rects: ColorPickerLayoutRects::default(),
            swatch_groups: build_swatch_groups(None),
            swatch_group_idx: 0,
            swatch_item_idx: 0,
            grid_cursor: rgb_to_ansi256(default_rgb.0, default_rgb.1, default_rgb.2),
            truecolor_rgb: default_rgb,
            hsl: rgb_to_hsl(default_rgb.0, default_rgb.1, default_rgb.2),
            hsl_dirty: false,
            truecolor_focus: TruecolorFocus::CanvasSL,
            hex_input_active: false,
            hex_buffer: String::new(),
            hex_error: None,
        }
    }
}

impl ColorPickerState {
    /// Opens the Visual Color Picker for `target` starting from `current_color`, populating
    /// swatches from `palette` and choosing the initial tab based on `level` and `current_color`.
    pub fn open(
        &mut self,
        target: ColorPickerTarget,
        current_color: Option<ColorSpec>,
        palette: Option<&ThemePalette>,
        level: ResolvedColorLevel,
    ) {
        self.open = true;
        self.target = Some(target);
        self.original_color = current_color;
        self.staged_color = current_color;
        self.staged_preview = None;
        self.layout_rects.clear();
        self.swatch_groups = build_swatch_groups(palette);
        self.swatch_group_idx = 0;
        self.swatch_item_idx = 0;
        self.truecolor_focus = TruecolorFocus::CanvasSL;
        self.hex_input_active = false;
        self.hex_buffer.clear();
        self.hex_error = None;

        self.active_tab = initial_tab_for_color(current_color, level);

        if let Some(color) = current_color {
            self.sync_cursors_from_color(color);
        } else {
            let default_rgb = (0x89, 0xb4, 0xfa);
            self.truecolor_rgb = default_rgb;
            self.hsl = rgb_to_hsl(default_rgb.0, default_rgb.1, default_rgb.2);
            self.hsl_dirty = false;
            self.grid_cursor = rgb_to_ansi256(default_rgb.0, default_rgb.1, default_rgb.2);
        }
    }

    /// Closes the modal and clears transient hex input and staged preview state.
    pub fn close(&mut self) {
        self.open = false;
        self.target = None;
        self.staged_preview = None;
        self.layout_rects.clear();
        self.hex_input_active = false;
        self.hex_buffer.clear();
        self.hex_error = None;
    }

    /// Returns the currently staged color, preserving exact `truecolor_rgb` bytes when no HSL
    /// mutation has occurred.
    #[must_use]
    pub const fn staged_color(&self) -> Option<ColorSpec> {
        self.staged_color
    }

    /// Switches the active picker tab without mutating `staged_color`.
    pub fn set_tab(&mut self, tab: ColorPickerTab) {
        self.active_tab = tab;
    }

    /// Selects a concrete `color`, synchronizing the RGB shadow, HSL coordinates, 256-grid cursor,
    /// and matching swatch cursor.
    pub fn select_color(&mut self, color: ColorSpec) {
        self.staged_color = Some(color);
        self.hex_error = None;
        self.sync_cursors_from_color(color);
    }

    /// Clears the staged color to `None` (`Inherit`).
    pub fn select_inherit(&mut self) {
        self.staged_color = None;
        self.hex_input_active = false;
        self.hex_buffer.clear();
        self.hex_error = None;
    }

    /// Moves the `Swatches` tab cursor by `(dx, dy)` and stages the newly focused swatch.
    pub fn move_swatch(&mut self, dx: i16, dy: i16) {
        if self.swatch_groups.is_empty() {
            return;
        }
        let max_group = self.swatch_groups.len() - 1;
        let next_group = (self.swatch_group_idx as isize + isize::from(dy))
            .clamp(0, max_group as isize) as usize;

        let group_len = self.swatch_groups[next_group].items.len();
        if group_len == 0 {
            self.swatch_group_idx = next_group;
            self.swatch_item_idx = 0;
            return;
        }

        let max_item = group_len - 1;
        let base_item = self.swatch_item_idx.min(max_item);
        let next_item = (base_item as isize + isize::from(dx)).clamp(0, max_item as isize) as usize;
        self.select_swatch(next_group, next_item);
    }

    /// Focuses and stages the swatch at `(group, item)` if in bounds.
    pub fn select_swatch(&mut self, group: usize, item: usize) {
        let Some(color) = self
            .swatch_groups
            .get(group)
            .and_then(|g| g.items.get(item))
            .map(|entry| entry.color)
        else {
            return;
        };
        self.swatch_group_idx = group;
        self.swatch_item_idx = item;
        self.staged_color = Some(color);
        self.hex_error = None;
        let rgb = color_spec_to_rgb(color);
        self.truecolor_rgb = rgb;
        self.hsl = rgb_to_hsl(rgb.0, rgb.1, rgb.2);
        self.hsl_dirty = false;
        self.grid_cursor = match color {
            ColorSpec::Ansi256(idx) => idx,
            ColorSpec::Basic(basic) => basic_color_to_ansi256(basic),
            ColorSpec::Rgb { r, g, b } => rgb_to_ansi256(r, g, b),
        };
    }

    /// Moves the `Grid256` cursor by `(dx, dy)` across System (`0..=15`), `6×36` Cube
    /// (`16..=231`), and Grayscale (`232..=255`) bands, staging `ColorSpec::Ansi256(grid_cursor)`.
    pub fn move_grid256(&mut self, dx: i16, dy: i16) {
        let current = grid256_from_index(self.grid_cursor);
        let (mut band_row, mut col, mut band_width) = match current {
            Grid256Row::System(c) => (0i16, i16::from(c), 16i16),
            Grid256Row::Cube { row, col } => (1 + i16::from(row), i16::from(col), 36i16),
            Grid256Row::Grayscale(c) => (7i16, i16::from(c), 24i16),
        };

        if dx != 0 {
            col = (col + dx).clamp(0, band_width - 1);
        }

        if dy != 0 {
            let next_band_row = (band_row + dy).clamp(0, 7);
            if next_band_row != band_row {
                let next_width = match next_band_row {
                    0 => 16i16,
                    1..=6 => 36i16,
                    _ => 24i16,
                };
                if next_width != band_width {
                    col = ((col * (next_width - 1)) / (band_width - 1)).clamp(0, next_width - 1);
                    band_width = next_width;
                }
                band_row = next_band_row;
            }
        }

        let target_row = match band_row {
            0 => Grid256Row::System(col.clamp(0, band_width - 1) as u8),
            1..=6 => Grid256Row::Cube {
                row: (band_row - 1) as u8,
                col: col.clamp(0, 35) as u8,
            },
            _ => Grid256Row::Grayscale(col.clamp(0, 23) as u8),
        };

        self.select_grid256(grid256_index(target_row));
    }

    /// Selects a specific xterm-256 index (`0..=255`) and stages `ColorSpec::Ansi256(index)`.
    pub fn select_grid256(&mut self, index: u8) {
        self.grid_cursor = index;
        let color = ColorSpec::Ansi256(index);
        self.staged_color = Some(color);
        self.hex_error = None;
        let rgb = ansi256_to_rgb(index);
        self.truecolor_rgb = rgb;
        self.hsl = rgb_to_hsl(rgb.0, rgb.1, rgb.2);
        self.hsl_dirty = false;
    }

    /// Steps Saturation and Lightness by `±5%` (default) or `±1%` (`fine == true`), clamping to
    /// `[0.0, 100.0]` and updating the staged `ColorSpec::Rgb`.
    pub fn step_truecolor_sl(&mut self, ds_steps: i16, dl_steps: i16, fine: bool) {
        let step = if fine { HSL_FINE_STEP } else { HSL_COARSE_STEP };
        let new_s = (self.hsl.1 + f32::from(ds_steps) * step).clamp(0.0, 100.0);
        let new_l = (self.hsl.2 + f32::from(dl_steps) * step).clamp(0.0, 100.0);
        self.set_truecolor_sl(new_s, new_l);
    }

    /// Steps Hue by `±5°` (default) or `±1°` (`fine == true`), wrapping cleanly within `[0.0, 360.0)`
    /// and updating the staged `ColorSpec::Rgb`.
    pub fn step_truecolor_hue(&mut self, dh_steps: i16, fine: bool) {
        let step = if fine { HSL_FINE_STEP } else { HSL_COARSE_STEP };
        let new_h = (self.hsl.0 + f32::from(dh_steps) * step).rem_euclid(360.0);
        self.set_truecolor_hue(new_h);
    }

    /// Sets Saturation and Lightness directly (`0.0..=100.0`), marks `hsl_dirty = true`, and
    /// updates `truecolor_rgb` and `staged_color`.
    pub fn set_truecolor_sl(&mut self, s: f32, l: f32) {
        self.hsl.1 = s.clamp(0.0, 100.0);
        self.hsl.2 = l.clamp(0.0, 100.0);
        self.hsl_dirty = true;
        self.apply_hsl_to_staged();
    }

    /// Sets Hue directly (wrapped into `[0.0, 360.0)`), marks `hsl_dirty = true`, and updates
    /// `truecolor_rgb` and `staged_color`.
    pub fn set_truecolor_hue(&mut self, h: f32) {
        let mut wrapped = h.rem_euclid(360.0);
        if wrapped >= 360.0 {
            wrapped = 0.0;
        }
        self.hsl.0 = wrapped;
        self.hsl_dirty = true;
        self.apply_hsl_to_staged();
    }

    /// Activates inline `#RRGGBB` quick-hex capture in the modal footer.
    pub fn begin_hex_input(&mut self) {
        self.hex_input_active = true;
        self.hex_buffer.clear();
        self.hex_buffer.push('#');
        self.hex_error = None;
    }

    /// Appends a character to the quick-hex buffer while capture is active.
    pub fn push_hex_char(&mut self, ch: char) {
        if !self.hex_input_active {
            return;
        }
        if ch == '#' && self.hex_buffer == "#" {
            return;
        }
        if ch.is_ascii_graphic() && self.hex_buffer.len() < 16 {
            self.hex_buffer.push(ch);
            self.hex_error = None;
        }
    }

    /// Deletes the last character from the quick-hex buffer.
    pub fn pop_hex_char(&mut self) {
        if !self.hex_input_active {
            return;
        }
        self.hex_buffer.pop();
        self.hex_error = None;
    }

    /// Cancels quick-hex capture without altering `staged_color`.
    pub fn cancel_hex_input(&mut self) {
        self.hex_input_active = false;
        self.hex_buffer.clear();
        self.hex_error = None;
    }

    /// Parses and commits `hex_buffer`.
    ///
    /// On valid `#RRGGBB` / `RRGGBB`, updates `truecolor_rgb`, syncs `hsl`, sets `hsl_dirty = false`,
    /// updates `staged_color`, exits quick-hex capture, and returns `true`. On invalid input, sets
    /// `hex_error` without mutating `staged_color` and returns `false`.
    pub fn commit_hex_input(&mut self) -> bool {
        match parse_quick_hex(&self.hex_buffer) {
            Ok(ColorSpec::Rgb { r, g, b }) => {
                self.truecolor_rgb = (r, g, b);
                self.hsl = rgb_to_hsl(r, g, b);
                self.hsl_dirty = false;
                self.staged_color = Some(ColorSpec::Rgb { r, g, b });
                self.grid_cursor = rgb_to_ansi256(r, g, b);
                self.hex_input_active = false;
                self.hex_buffer.clear();
                self.hex_error = None;
                true
            }
            Ok(other) => {
                self.select_color(other);
                self.hex_input_active = false;
                self.hex_buffer.clear();
                self.hex_error = None;
                true
            }
            Err(err) => {
                self.hex_error = Some(err);
                false
            }
        }
    }

    fn apply_hsl_to_staged(&mut self) {
        let (r, g, b) = hsl_to_rgb(self.hsl.0, self.hsl.1, self.hsl.2);
        self.truecolor_rgb = (r, g, b);
        self.staged_color = Some(ColorSpec::Rgb { r, g, b });
        self.grid_cursor = rgb_to_ansi256(r, g, b);
        self.hex_error = None;
    }

    fn sync_cursors_from_color(&mut self, color: ColorSpec) {
        let rgb = color_spec_to_rgb(color);
        self.truecolor_rgb = rgb;
        self.hsl = rgb_to_hsl(rgb.0, rgb.1, rgb.2);
        self.hsl_dirty = false;
        self.grid_cursor = match color {
            ColorSpec::Ansi256(idx) => idx,
            ColorSpec::Basic(basic) => basic_color_to_ansi256(basic),
            ColorSpec::Rgb { r, g, b } => rgb_to_ansi256(r, g, b),
        };
        if let Some((group_idx, item_idx)) = self.find_swatch_match(color) {
            self.swatch_group_idx = group_idx;
            self.swatch_item_idx = item_idx;
        }
    }

    fn find_swatch_match(&self, color: ColorSpec) -> Option<(usize, usize)> {
        for (g_idx, group) in self.swatch_groups.iter().enumerate() {
            for (i_idx, item) in group.items.iter().enumerate() {
                if item.color == color {
                    return Some((g_idx, i_idx));
                }
            }
        }
        None
    }
}

/// Computes the deterministic initial [`ColorPickerTab`] for `current_color` under `level`.
#[must_use]
pub const fn initial_tab_for_color(
    current_color: Option<ColorSpec>,
    level: ResolvedColorLevel,
) -> ColorPickerTab {
    match level {
        ResolvedColorLevel::Basic16 | ResolvedColorLevel::None => ColorPickerTab::Swatches,
        ResolvedColorLevel::Ansi256 | ResolvedColorLevel::Truecolor => match current_color {
            Some(ColorSpec::Rgb { .. }) => ColorPickerTab::Truecolor,
            Some(ColorSpec::Ansi256(_)) => ColorPickerTab::Grid256,
            Some(ColorSpec::Basic(_)) | None => ColorPickerTab::Swatches,
        },
    }
}

/// Computes the adaptive bounding rectangle for the Visual Color Picker modal.
///
/// When `middle_area.height >= 12` (covering `160x45`, `120x35`, `80x24`, and `60x20`), anchors
/// centered inside `middle_area` so `[4] Live Preview` remains completely uncovered below. When
/// `middle_area.height < 12` (e.g., `40x12`), expands cleanly over `frame_area`.
#[must_use]
pub fn compute_picker_modal_rect(frame_area: Rect, middle_area: Rect) -> Rect {
    let (host, max_h) = if middle_area.height >= 12 {
        (middle_area, middle_area.height.clamp(12, 20))
    } else {
        (frame_area, frame_area.height.min(18))
    };
    let width = host.width.min(84);
    let height = max_h.min(host.height);
    let x = host.x.saturating_add(host.width.saturating_sub(width) / 2);
    let y = host
        .y
        .saturating_add(host.height.saturating_sub(height) / 2);
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// Maps a mouse click `(col, row)` inside `sl_canvas_rect` to `(saturation, lightness)` in
/// `[0.0, 100.0]`, where left→right maps `s = 0..=100` and top→bottom maps `l = 100..=0`.
#[must_use]
pub fn map_sl_canvas_click(rect: Rect, col: u16, row: u16) -> Option<(f32, f32)> {
    if rect.width == 0
        || rect.height == 0
        || col < rect.x
        || col >= rect.right()
        || row < rect.y
        || row >= rect.bottom()
    {
        return None;
    }
    let rel_x = col - rect.x;
    let rel_y = row - rect.y;
    let s = if rect.width <= 1 {
        50.0
    } else {
        (f32::from(rel_x) / f32::from(rect.width - 1)) * 100.0
    };
    let l = if rect.height <= 1 {
        50.0
    } else {
        100.0 - (f32::from(rel_y) / f32::from(rect.height - 1)) * 100.0
    };
    Some((s.clamp(0.0, 100.0), l.clamp(0.0, 100.0)))
}

/// Maps a mouse click `(col, row)` inside `hue_slider_rect` to Hue in `[0.0, 360.0)`.
#[must_use]
pub fn map_hue_slider_click(rect: Rect, col: u16, row: u16) -> Option<f32> {
    if rect.width == 0
        || rect.height == 0
        || col < rect.x
        || col >= rect.right()
        || row < rect.y
        || row >= rect.bottom()
    {
        return None;
    }
    let rel_x = col - rect.x;
    let h = if rect.width <= 1 {
        0.0
    } else {
        (f32::from(rel_x) / f32::from(rect.width)) * 360.0
    };
    Some(h.rem_euclid(360.0))
}

/// Renders the Option A rounded 3-tab Visual Color Picker modal and populates
/// `app.color_picker.layout_rects` for exact mouse hit-testing.
pub fn render_color_picker_modal(
    frame: &mut Frame<'_>,
    app: &mut WorkbenchApp,
    frame_area: Rect,
    middle_area: Rect,
) {
    if !app.color_picker.open {
        return;
    }
    app.color_picker.layout_rects.clear();

    let window_rect = compute_picker_modal_rect(frame_area, middle_area);
    if window_rect.width < 10 || window_rect.height < 6 {
        return;
    }
    app.color_picker.layout_rects.window_rect = window_rect;

    frame.render_widget(Clear, window_rect);

    let title = app.color_picker.target.as_ref().map_or_else(
        || " Color Picker ".to_owned(),
        |t| format!(" {} ", t.title()),
    );
    let block = rounded_block(
        title,
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    );
    let inner = block.inner(window_rect);
    frame.render_widget(block, window_rect);

    // Top-right soft pill `( × Close )` button on the modal border.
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
        app.color_picker.layout_rects.close_button_rect = close_rect;
        frame.render_widget(Paragraph::new(close_span), close_rect);
    }

    if inner.width == 0 || inner.height < 4 {
        return;
    }

    let level = app.resolved_color_level();
    let icons = app.icons();
    let reference_colors = app.color_picker_reference_colors();

    // Row 0: Tab strip.
    let tab_row = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width,
        height: 1,
    };
    render_tab_strip(frame, &mut app.color_picker, tab_row, icons);

    // Bottom 2 rows: Persistent footer (status/WCAG/hex + action pills).
    let footer_h = 2u16.min(inner.height.saturating_sub(2));
    let footer_y = inner.bottom().saturating_sub(footer_h);
    let body_rect = Rect {
        x: inner.x,
        y: inner.y.saturating_add(1),
        width: inner.width,
        height: footer_y.saturating_sub(inner.y.saturating_add(1)),
    };

    match app.color_picker.active_tab {
        ColorPickerTab::Swatches => {
            render_swatches_body(frame, &mut app.color_picker, body_rect, level, icons);
        }
        ColorPickerTab::Grid256 => {
            render_grid256_body(frame, &mut app.color_picker, body_rect, level);
        }
        ColorPickerTab::Truecolor => {
            render_truecolor_body(frame, &mut app.color_picker, body_rect, level);
        }
    }

    let footer_rect = Rect {
        x: inner.x,
        y: footer_y,
        width: inner.width,
        height: footer_h,
    };
    render_picker_footer(
        frame,
        &mut app.color_picker,
        footer_rect,
        level,
        reference_colors,
    );
}

fn render_tab_strip(
    frame: &mut Frame<'_>,
    picker: &mut ColorPickerState,
    area: Rect,
    icons: crate::tui::icons::TuiIcons,
) {
    let compact = area.width < 44;
    let mut cursor_x = area.x;
    for (idx, &tab) in ColorPickerTab::ALL.iter().enumerate() {
        let label = if compact {
            tab.compact_label()
        } else {
            tab.label()
        };
        let pill_w = soft_pill_width(label, false, icons);
        if cursor_x.saturating_add(pill_w) > area.right() {
            break;
        }
        let active = picker.active_tab == tab;
        let (fg, bg, bold) = if active {
            (Color::Black, Color::Cyan, true)
        } else {
            (Color::Gray, Color::Reset, false)
        };
        let rect = Rect {
            x: cursor_x,
            y: area.y,
            width: pill_w,
            height: 1,
        };
        picker.layout_rects.tab_rects[idx] = (tab, rect);
        frame.render_widget(
            Paragraph::new(Line::from(soft_pill_spans(
                label, fg, bg, bold, active, icons,
            ))),
            rect,
        );
        cursor_x = cursor_x.saturating_add(pill_w).saturating_add(1);
    }

    // Subtle right-aligned shortcut hint when horizontal space permits.
    let hint = "1-3 Tab · # Hex";
    let hint_w = u16::try_from(display_width_plain(hint)).unwrap_or(0);
    if area.right() >= cursor_x.saturating_add(hint_w).saturating_add(1) {
        let hint_rect = Rect {
            x: area.right().saturating_sub(hint_w),
            y: area.y,
            width: hint_w,
            height: 1,
        };
        frame.render_widget(
            Paragraph::new(Span::styled(hint, Style::default().fg(Color::DarkGray))),
            hint_rect,
        );
    }
}

enum SwatchVirtualRow<'a> {
    Heading(&'a str),
    Chips(Vec<(usize, usize, u16, u16)>),
}

fn render_swatches_body(
    frame: &mut Frame<'_>,
    picker: &mut ColorPickerState,
    area: Rect,
    level: ResolvedColorLevel,
    icons: crate::tui::icons::TuiIcons,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let mut rows: Vec<SwatchVirtualRow<'_>> = Vec::new();
    let mut selected_vrow = 0usize;
    let compact_chips = area.width < 46;

    for (g_idx, group) in picker.swatch_groups.iter().enumerate() {
        rows.push(SwatchVirtualRow::Heading(group.title));
        let mut current_row: Vec<(usize, usize, u16, u16)> = Vec::new();
        let mut cursor_x = 0u16;

        for (i_idx, item) in group.items.iter().enumerate() {
            let chip_label = swatch_chip_text(&item.label, compact_chips);
            let chip_w = u16::try_from(display_width_plain(&chip_label))
                .unwrap_or(4)
                .min(area.width);
            if !current_row.is_empty() && cursor_x.saturating_add(chip_w) > area.width {
                rows.push(SwatchVirtualRow::Chips(current_row));
                current_row = Vec::new();
                cursor_x = 0;
            }
            if g_idx == picker.swatch_group_idx && i_idx == picker.swatch_item_idx {
                selected_vrow = rows.len();
            }
            current_row.push((g_idx, i_idx, cursor_x, chip_w));
            cursor_x = cursor_x.saturating_add(chip_w).saturating_add(1);
        }
        if !current_row.is_empty() {
            rows.push(SwatchVirtualRow::Chips(current_row));
        }
    }

    let vis_h = usize::from(area.height);
    let max_scroll = rows.len().saturating_sub(vis_h);
    let scroll = if selected_vrow >= vis_h {
        (selected_vrow + 1 - vis_h).min(max_scroll)
    } else {
        0
    };

    for (offset, vrow) in rows.iter().skip(scroll).take(vis_h).enumerate() {
        let row_y = area.y.saturating_add(u16::try_from(offset).unwrap_or(0));
        match vrow {
            SwatchVirtualRow::Heading(title) => {
                let clipped = truncate_to_width(title, usize::from(area.width));
                frame.render_widget(
                    Paragraph::new(Span::styled(
                        clipped.text,
                        Style::default()
                            .fg(Color::DarkGray)
                            .add_modifier(Modifier::BOLD),
                    )),
                    Rect {
                        x: area.x,
                        y: row_y,
                        width: area.width,
                        height: 1,
                    },
                );
            }
            SwatchVirtualRow::Chips(chips) => {
                for &(g_idx, i_idx, rel_x, chip_w) in chips {
                    let item = &picker.swatch_groups[g_idx].items[i_idx];
                    let chip_rect = Rect {
                        x: area.x.saturating_add(rel_x),
                        y: row_y,
                        width: chip_w,
                        height: 1,
                    };
                    picker
                        .layout_rects
                        .swatch_rects
                        .push((g_idx, i_idx, chip_rect));

                    let selected =
                        g_idx == picker.swatch_group_idx && i_idx == picker.swatch_item_idx;
                    let swatch_color = color_spec_to_ratatui(item.color, level);
                    let short_name = swatch_short_label(&item.label, compact_chips);
                    let (bg, text_fg, bold) = if selected {
                        (Color::Cyan, Color::Black, true)
                    } else {
                        (Color::DarkGray, Color::White, false)
                    };
                    let dot_style = Style::default()
                        .fg(swatch_color.unwrap_or(text_fg))
                        .bg(bg)
                        .add_modifier(Modifier::BOLD);
                    let mut text_style = Style::default().fg(text_fg).bg(bg);
                    if bold {
                        text_style = text_style.add_modifier(Modifier::BOLD);
                    }
                    let chip_label = swatch_chip_text(&item.label, compact_chips);
                    let full_chip_w = u16::try_from(display_width_plain(&chip_label)).unwrap_or(4);
                    let line = if icons.enabled && chip_w >= 4 && chip_w >= full_chip_w {
                        let cap_style = Style::default().fg(bg);
                        Line::from(vec![
                            Span::styled(icons.pill_left, cap_style),
                            Span::styled("\u{25cf}", dot_style),
                            Span::styled(format!(" {short_name}"), text_style),
                            Span::styled(icons.pill_right, cap_style),
                        ])
                    } else {
                        Line::from(vec![
                            Span::styled(" ", text_style),
                            Span::styled("\u{25cf}", dot_style),
                            Span::styled(format!(" {short_name} "), text_style),
                        ])
                    };
                    frame.render_widget(Paragraph::new(line), chip_rect);
                }
            }
        }
    }
}

fn swatch_short_label(label: &str, compact: bool) -> String {
    if !compact {
        return label.to_owned();
    }
    let stripped = label.strip_prefix("Bright").unwrap_or(label);
    let prefix = if label.starts_with("Bright") {
        "B."
    } else {
        ""
    };
    let short: String = stripped.chars().take(4).collect();
    format!("{prefix}{short}")
}

fn swatch_chip_text(label: &str, compact: bool) -> String {
    format!(" \u{25cf} {} ", swatch_short_label(label, compact))
}

fn render_grid256_body(
    frame: &mut Frame<'_>,
    picker: &mut ColorPickerState,
    area: Rect,
    level: ResolvedColorLevel,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let cube_cell_w: u16 = if area.width >= 78 { 2 } else { 1 };
    let sys_cell_w: u16 = if area.width >= 36 { 2 } else { 1 };
    let gray_cell_w: u16 = if area.width >= 52 { 2 } else { 1 };

    let show_headers = area.height >= 11;

    // Build virtual grid lines: either a section header or a band row (0 = System, 1..=6 = Cube, 7 = Grayscale).
    enum GridLine {
        Header(&'static str),
        Band(u8),
    }

    let mut lines = Vec::with_capacity(11);
    if show_headers {
        lines.push(GridLine::Header("System 0\u{2013}15"));
    }
    lines.push(GridLine::Band(0));
    if show_headers {
        lines.push(GridLine::Header("6\u{00d7}36 Color Cube 16\u{2013}231"));
    }
    for r in 1..=6u8 {
        lines.push(GridLine::Band(r));
    }
    if show_headers {
        lines.push(GridLine::Header("Grayscale 232\u{2013}255"));
    }
    lines.push(GridLine::Band(7));

    let active_band = match grid256_from_index(picker.grid_cursor) {
        Grid256Row::System(_) => 0u8,
        Grid256Row::Cube { row, .. } => 1 + row,
        Grid256Row::Grayscale(_) => 7u8,
    };
    let active_line_idx = lines
        .iter()
        .position(|l| matches!(l, GridLine::Band(b) if *b == active_band))
        .unwrap_or(0);

    let vis_h = usize::from(area.height);
    let max_scroll = lines.len().saturating_sub(vis_h);
    let scroll = if active_line_idx >= vis_h {
        (active_line_idx + 1 - vis_h).min(max_scroll)
    } else {
        0
    };

    for (offset, gline) in lines.iter().skip(scroll).take(vis_h).enumerate() {
        let row_y = area.y.saturating_add(u16::try_from(offset).unwrap_or(0));
        match *gline {
            GridLine::Header(title) => {
                frame.render_widget(
                    Paragraph::new(Span::styled(
                        title,
                        Style::default()
                            .fg(Color::DarkGray)
                            .add_modifier(Modifier::BOLD),
                    )),
                    Rect {
                        x: area.x,
                        y: row_y,
                        width: area.width,
                        height: 1,
                    },
                );
            }
            GridLine::Band(band) => {
                let (count, cell_w) = match band {
                    0 => (16u8, sys_cell_w),
                    1..=6 => (36u8, cube_cell_w),
                    _ => (24u8, gray_cell_w),
                };
                let mut spans = Vec::with_capacity(usize::from(count));
                for col in 0..count {
                    let cell_x = area.x.saturating_add(u16::from(col) * cell_w);
                    if cell_x.saturating_add(cell_w) > area.right() {
                        break;
                    }
                    let idx = match band {
                        0 => grid256_index(Grid256Row::System(col)),
                        1..=6 => grid256_index(Grid256Row::Cube { row: band - 1, col }),
                        _ => grid256_index(Grid256Row::Grayscale(col)),
                    };
                    let cell_rect = Rect {
                        x: cell_x,
                        y: row_y,
                        width: cell_w,
                        height: 1,
                    };
                    picker.layout_rects.grid_cell_rects.push((idx, cell_rect));

                    let ratatui_color = color_spec_to_ratatui(ColorSpec::Ansi256(idx), level);
                    let selected = idx == picker.grid_cursor;
                    let span = if selected {
                        let contrast_fg = if relative_luminance(ansi256_to_rgb(idx)) > 0.35 {
                            Color::Black
                        } else {
                            Color::White
                        };
                        let glyph = if cell_w == 2 { "\u{25c6} " } else { "\u{25c6}" };
                        Span::styled(
                            glyph,
                            Style::default()
                                .fg(contrast_fg)
                                .bg(ratatui_color.unwrap_or(Color::Cyan))
                                .add_modifier(Modifier::BOLD),
                        )
                    } else if let Some(c) = ratatui_color {
                        let glyph = if cell_w == 2 {
                            "\u{2588}\u{2588}"
                        } else {
                            "\u{2588}"
                        };
                        Span::styled(glyph, Style::default().fg(c))
                    } else {
                        let glyph = if cell_w == 2 {
                            "\u{2592}\u{2592}"
                        } else {
                            "\u{2592}"
                        };
                        Span::styled(glyph, Style::default().fg(Color::DarkGray))
                    };
                    spans.push(span);
                }
                frame.render_widget(
                    Paragraph::new(Line::from(spans)),
                    Rect {
                        x: area.x,
                        y: row_y,
                        width: area.width,
                        height: 1,
                    },
                );
            }
        }
    }
}

fn render_truecolor_body(
    frame: &mut Frame<'_>,
    picker: &mut ColorPickerState,
    area: Rect,
    level: ResolvedColorLevel,
) {
    if area.width == 0 || area.height < 3 {
        return;
    }

    // Reserve bottom 2 rows: Hue slider bar + H/S/L & R/G/B readout.
    let readout_y = area.bottom().saturating_sub(1);
    let hue_y = area.bottom().saturating_sub(2);
    let canvas_h = hue_y.saturating_sub(area.y);

    // 1. 2D half-block (`▀`) Saturation × Lightness spectrum canvas.
    if canvas_h > 0 {
        let canvas_rect = Rect {
            x: area.x,
            y: area.y,
            width: area.width,
            height: canvas_h,
        };
        picker.layout_rects.sl_canvas_rect = canvas_rect;

        let w = usize::from(canvas_rect.width);
        let h_rows = usize::from(canvas_rect.height);
        let total_sub_rows = (h_rows * 2).max(2);
        let cur_cx = if w <= 1 {
            0
        } else {
            ((picker.hsl.1 / 100.0) * (w - 1) as f32)
                .round()
                .clamp(0.0, (w - 1) as f32) as usize
        };
        let cur_cy = if h_rows <= 1 {
            0
        } else {
            (((100.0 - picker.hsl.2) / 100.0) * (h_rows - 1) as f32)
                .round()
                .clamp(0.0, (h_rows - 1) as f32) as usize
        };
        let canvas_focused = picker.truecolor_focus == TruecolorFocus::CanvasSL;

        for cy in 0..h_rows {
            let y_top = cy * 2;
            let y_bot = cy * 2 + 1;
            let l_top = 100.0 - (y_top as f32 / (total_sub_rows - 1) as f32) * 100.0;
            let l_bot = 100.0 - (y_bot as f32 / (total_sub_rows - 1) as f32) * 100.0;
            let mut spans = Vec::with_capacity(w);
            for cx in 0..w {
                let s = if w <= 1 {
                    50.0
                } else {
                    (cx as f32 / (w - 1) as f32) * 100.0
                };
                if cx == cur_cx && cy == cur_cy {
                    let (r, g, b) = picker.truecolor_rgb;
                    let bg = color_spec_to_ratatui(ColorSpec::Rgb { r, g, b }, level)
                        .unwrap_or(Color::Cyan);
                    let fg = if relative_luminance((r, g, b)) > 0.35 {
                        Color::Black
                    } else {
                        Color::White
                    };
                    let glyph = if canvas_focused {
                        "\u{25c6}"
                    } else {
                        "\u{25cb}"
                    };
                    spans.push(Span::styled(
                        glyph,
                        Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
                    ));
                } else {
                    let (tr, tg, tb) = hsl_to_rgb(picker.hsl.0, s, l_top);
                    let (br, bg_c, bb) = hsl_to_rgb(picker.hsl.0, s, l_bot);
                    let top_c = color_spec_to_ratatui(
                        ColorSpec::Rgb {
                            r: tr,
                            g: tg,
                            b: tb,
                        },
                        level,
                    );
                    let bot_c = color_spec_to_ratatui(
                        ColorSpec::Rgb {
                            r: br,
                            g: bg_c,
                            b: bb,
                        },
                        level,
                    );
                    if let (Some(fg), Some(bg)) = (top_c, bot_c) {
                        spans.push(Span::styled("\u{2580}", Style::default().fg(fg).bg(bg)));
                    } else {
                        spans.push(Span::styled(
                            "\u{2592}",
                            Style::default().fg(Color::DarkGray),
                        ));
                    }
                }
            }
            frame.render_widget(
                Paragraph::new(Line::from(spans)),
                Rect {
                    x: canvas_rect.x,
                    y: canvas_rect.y.saturating_add(u16::try_from(cy).unwrap_or(0)),
                    width: canvas_rect.width,
                    height: 1,
                },
            );
        }
    }

    // 2. Interactive rainbow Hue slider bar.
    let hue_focused = picker.truecolor_focus == TruecolorFocus::HueSlider;
    let hue_prefix = if hue_focused { "\u{25b8}Hue " } else { " Hue " };
    let prefix_w = u16::try_from(display_width_plain(hue_prefix)).unwrap_or(5);
    let slider_w = area.width.saturating_sub(prefix_w);
    frame.render_widget(
        Paragraph::new(Span::styled(
            hue_prefix,
            if hue_focused {
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray)
            },
        )),
        Rect {
            x: area.x,
            y: hue_y,
            width: prefix_w.min(area.width),
            height: 1,
        },
    );

    if slider_w > 0 {
        let hue_rect = Rect {
            x: area.x.saturating_add(prefix_w),
            y: hue_y,
            width: slider_w,
            height: 1,
        };
        picker.layout_rects.hue_slider_rect = hue_rect;

        let sw = usize::from(slider_w);
        let active_col = ((picker.hsl.0 / 360.0) * sw as f32)
            .floor()
            .clamp(0.0, (sw.saturating_sub(1)) as f32) as usize;
        let mut spans = Vec::with_capacity(sw);
        for x in 0..sw {
            let hue = (x as f32 / sw as f32) * 360.0;
            let (r, g, b) = hsl_to_rgb(hue, 100.0, 50.0);
            let col_color = color_spec_to_ratatui(ColorSpec::Rgb { r, g, b }, level);
            if x == active_col {
                let fg = if relative_luminance((r, g, b)) > 0.35 {
                    Color::Black
                } else {
                    Color::White
                };
                let marker = if hue_focused { "\u{25c6}" } else { "\u{25b2}" };
                spans.push(Span::styled(
                    marker,
                    Style::default()
                        .fg(fg)
                        .bg(col_color.unwrap_or(Color::Cyan))
                        .add_modifier(Modifier::BOLD),
                ));
            } else if let Some(c) = col_color {
                spans.push(Span::styled("\u{2588}", Style::default().fg(c)));
            } else {
                spans.push(Span::styled(
                    "\u{2500}",
                    Style::default().fg(Color::DarkGray),
                ));
            }
        }
        frame.render_widget(Paragraph::new(Line::from(spans)), hue_rect);
    }

    // 3. H/S/L and R/G/B live readout row.
    let (h, s, l) = picker.hsl;
    let (r, g, b) = picker.truecolor_rgb;
    let focus_hint = if hue_focused {
        "Space: S\u{00d7}L"
    } else {
        "Space: Hue"
    };
    let full_readout = format!(
        "H:{:3.0}\u{00b0} S:{:3.0}% L:{:3.0}%  R:{r:3} G:{g:3} B:{b:3}  ({focus_hint})",
        h.round(),
        s.round(),
        l.round(),
    );
    let compact_readout = format!(
        "H:{:.0}\u{00b0} S:{:.0}% L:{:.0}% RGB:{r},{g},{b}",
        h.round(),
        s.round(),
        l.round(),
    );
    let text = if display_width_plain(&full_readout) <= usize::from(area.width) {
        full_readout
    } else {
        truncate_to_width(&compact_readout, usize::from(area.width)).text
    };
    frame.render_widget(
        Paragraph::new(Span::styled(text, Style::default().fg(Color::Gray))),
        Rect {
            x: area.x,
            y: readout_y,
            width: area.width,
            height: 1,
        },
    );
}

fn render_picker_footer(
    frame: &mut Frame<'_>,
    picker: &mut ColorPickerState,
    area: Rect,
    level: ResolvedColorLevel,
    reference_colors: (Option<ColorSpec>, Option<ColorSpec>, Option<ColorSpec>),
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    // Row 1: live swatch + label + WCAG contrast badge + downsampling notice (or quick-hex capture).
    let row1 = Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: 1,
    };
    if picker.hex_input_active {
        let mut spans = vec![
            Span::styled(
                "Hex: ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{}_", picker.hex_buffer),
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
        ];
        if let Some(ref err) = picker.hex_error {
            spans.push(Span::styled(
                format!(" {err}"),
                Style::default()
                    .fg(Color::LightRed)
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            spans.push(Span::styled(
                " (Enter apply \u{00b7} Esc cancel)",
                Style::default().fg(Color::DarkGray),
            ));
        }
        frame.render_widget(Paragraph::new(Line::from(spans)), row1);
    } else {
        let mut spans = Vec::new();
        if let Some(staged) = picker.staged_color {
            let swatch_style = match color_spec_to_ratatui(staged, level) {
                Some(c) => Style::default().fg(c),
                None => Style::default().fg(Color::DarkGray),
            };
            spans.push(Span::styled("\u{2588}\u{2588} ", swatch_style));
        } else {
            spans.push(Span::styled(
                "\u{2591}\u{2591} ",
                Style::default().fg(Color::DarkGray),
            ));
        }
        spans.push(Span::styled(
            format_color_spec_label(picker.staged_color),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ));

        if let Some(staged) = picker.staged_color {
            let editing_bg = picker.target.as_ref().is_some_and(ColorPickerTarget::is_bg);
            let readout = evaluate_contrast(
                staged,
                editing_bg,
                reference_colors.0,
                reference_colors.1,
                reference_colors.2,
            );
            let grade_color = match readout.grade {
                ContrastGrade::Aaa => Color::Green,
                ContrastGrade::Aa => Color::Cyan,
                ContrastGrade::Large => Color::Yellow,
                ContrastGrade::Low => Color::LightRed,
            };
            spans.push(Span::raw("  "));
            spans.push(Span::styled(
                format!(
                    "Aa {:.1}:1 {} ({})",
                    readout.ratio,
                    readout.grade.label(),
                    readout.source.label()
                ),
                Style::default()
                    .fg(grade_color)
                    .add_modifier(Modifier::BOLD),
            ));
        }

        if let Some(notice) = downsampling_notice(picker.staged_color, level) {
            spans.push(Span::raw("  "));
            spans.push(Span::styled(notice, Style::default().fg(Color::Yellow)));
        }

        frame.render_widget(Paragraph::new(Line::from(spans)), row1);
    }

    // Row 2: clickable action soft pills `( # Hex )`, `( ✓ Apply )`, `( ○ Inherit )`, `( × Cancel )`.
    if area.height >= 2 {
        let row2_y = area.y.saturating_add(1);
        let compact = area.width < 48;
        let pills: [(&str, Color, bool, usize); 4] = if compact {
            [
                ("#", Color::Yellow, false, 0),
                ("\u{2713} Apply", Color::Green, true, 1),
                ("\u{25cb} Inh", Color::Cyan, false, 2),
                ("\u{00d7} Esc", Color::LightRed, false, 3),
            ]
        } else {
            [
                ("# Hex", Color::Yellow, false, 0),
                ("\u{2713} Apply", Color::Green, true, 1),
                ("\u{25cb} Inherit", Color::Cyan, false, 2),
                ("\u{00d7} Cancel", Color::LightRed, false, 3),
            ]
        };

        let mut cursor_x = area.x;
        for (label, fg, bold, slot_idx) in pills {
            let span = action_pill_span(label, fg, bold);
            let w = u16::try_from(display_width_plain(span.content.as_ref())).unwrap_or(0);
            if w == 0 || cursor_x.saturating_add(w) > area.right() {
                continue;
            }
            let rect = Rect {
                x: cursor_x,
                y: row2_y,
                width: w,
                height: 1,
            };
            match slot_idx {
                0 => picker.layout_rects.hex_trigger_rect = rect,
                1 => picker.layout_rects.apply_rect = rect,
                2 => picker.layout_rects.inherit_rect = rect,
                _ => picker.layout_rects.cancel_rect = rect,
            }
            frame.render_widget(Paragraph::new(span), rect);
            cursor_x = cursor_x.saturating_add(w).saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inspector_fg_target() -> ColorPickerTarget {
        ColorPickerTarget::Inspector {
            slot: ColorSlot::Fg,
            title: "Model · Foreground".to_owned(),
        }
    }

    fn settings_bg_target() -> ColorPickerTarget {
        ColorPickerTarget::Settings {
            slot: GlobalColorSlot::Bg,
            title: "Global Background".to_owned(),
        }
    }

    #[test]
    fn lossless_rgb_shadow_preserves_exact_bytes_until_hsl_mutation() {
        let mut picker = ColorPickerState::default();
        let initial = ColorSpec::Rgb {
            r: 0x89,
            g: 0xb4,
            b: 0xfa,
        };
        picker.open(
            inspector_fg_target(),
            Some(initial),
            None,
            ResolvedColorLevel::Truecolor,
        );

        assert!(picker.open);
        assert_eq!(picker.active_tab, ColorPickerTab::Truecolor);
        assert!(!picker.hsl_dirty);
        assert_eq!(picker.truecolor_rgb, (137, 180, 250));
        assert_eq!(picker.staged_color(), Some(initial));

        // Switching tabs without moving does not mutate or drift the staged RGB bytes.
        picker.set_tab(ColorPickerTab::Swatches);
        picker.set_tab(ColorPickerTab::Truecolor);
        assert!(!picker.hsl_dirty);
        assert_eq!(picker.staged_color(), Some(initial));
    }

    #[test]
    fn hsl_stepping_uses_coarse_5_and_fine_1_with_clamping_and_wrapping() {
        let mut picker = ColorPickerState::default();
        picker.open(
            inspector_fg_target(),
            Some(ColorSpec::Rgb {
                r: 0x89,
                g: 0xb4,
                b: 0xfa,
            }),
            None,
            ResolvedColorLevel::Truecolor,
        );
        let (h0, s0, l0) = picker.hsl;

        // Default coarse step: +5% S, -5% L
        picker.step_truecolor_sl(1, -1, false);
        assert!(picker.hsl_dirty);
        assert!((picker.hsl.1 - (s0 + 5.0).min(100.0)).abs() < 1e-4);
        assert!((picker.hsl.2 - (l0 - 5.0).max(0.0)).abs() < 1e-4);

        // Fine step: -1% S, +1% L
        let (_, s1, l1) = picker.hsl;
        picker.step_truecolor_sl(-1, 1, true);
        assert!((picker.hsl.1 - (s1 - 1.0).max(0.0)).abs() < 1e-4);
        assert!((picker.hsl.2 - (l1 + 1.0).min(100.0)).abs() < 1e-4);

        // Coarse hue step: +5°, fine hue step: -1°
        picker.step_truecolor_hue(1, false);
        assert!((picker.hsl.0 - (h0 + 5.0).rem_euclid(360.0)).abs() < 1e-4);
        let h1 = picker.hsl.0;
        picker.step_truecolor_hue(-1, true);
        assert!((picker.hsl.0 - (h1 - 1.0).rem_euclid(360.0)).abs() < 1e-4);

        // Wrapping across 0° / 360° boundary
        picker.set_truecolor_hue(2.0);
        picker.step_truecolor_hue(-1, false);
        assert!((picker.hsl.0 - 357.0).abs() < 1e-4);
        picker.step_truecolor_hue(1, false);
        assert!((picker.hsl.0 - 2.0).abs() < 1e-4);

        // Clamping S/L at 0% and 100%
        picker.set_truecolor_sl(98.0, 2.0);
        picker.step_truecolor_sl(1, -1, false);
        assert!((picker.hsl.1 - 100.0).abs() < 1e-4);
        assert!(picker.hsl.2.abs() < 1e-4);
    }

    #[test]
    fn rgb_hsl_roundtrip_matches_primary_and_gray_colors() {
        let cases = [
            (0, 0, 0),
            (255, 255, 255),
            (128, 128, 128),
            (255, 0, 0),
            (0, 255, 0),
            (0, 0, 255),
            (255, 255, 0),
            (0, 255, 255),
            (255, 0, 255),
        ];
        for (r, g, b) in cases {
            let (h, s, l) = rgb_to_hsl(r, g, b);
            assert!((0.0..360.0).contains(&h));
            assert!((0.0..=100.0).contains(&s));
            assert!((0.0..=100.0).contains(&l));
            assert_eq!(hsl_to_rgb(h, s, l), (r, g, b));
        }
    }

    #[test]
    fn wcag_contrast_ratios_grades_and_baseline_cascade_labels() {
        // Pure black on pure white == 21.0:1 AAA
        let bw = contrast_ratio((0, 0, 0), (255, 255, 255));
        assert!((bw - 21.0).abs() < 1e-4);
        assert_eq!(ContrastGrade::from_ratio(bw), ContrastGrade::Aaa);
        assert_eq!(ContrastGrade::Aaa.label(), "AAA");
        assert_eq!(ContrastGrade::Aa.label(), "AA");
        assert_eq!(ContrastGrade::Large.label(), "LG");
        assert_eq!(ContrastGrade::Low.label(), "LOW");

        // Same color == 1.0:1 LOW
        let same = contrast_ratio((100, 120, 140), (100, 120, 140));
        assert!((same - 1.0).abs() < 1e-4);
        assert_eq!(ContrastGrade::from_ratio(same), ContrastGrade::Low);

        // Foreground slot with explicit opposite bg -> "vs bg"
        let explicit_fg = evaluate_contrast(
            ColorSpec::Rgb {
                r: 255,
                g: 255,
                b: 255,
            },
            false,
            Some(ColorSpec::Rgb { r: 0, g: 0, b: 0 }),
            None,
            None,
        );
        assert!((explicit_fg.ratio - 21.0).abs() < 1e-4);
        assert_eq!(explicit_fg.grade, ContrastGrade::Aaa);
        assert_eq!(explicit_fg.source, ContrastSource::ExplicitBg);
        assert_eq!(explicit_fg.source.label(), "vs bg");

        // Background slot with explicit global fg -> "vs fg"
        let explicit_bg = evaluate_contrast(
            ColorSpec::Rgb { r: 0, g: 0, b: 0 },
            true,
            None,
            Some(ColorSpec::Rgb {
                r: 255,
                g: 255,
                b: 255,
            }),
            None,
        );
        assert!((explicit_bg.ratio - 21.0).abs() < 1e-4);
        assert_eq!(explicit_bg.source, ContrastSource::ExplicitFg);
        assert_eq!(explicit_bg.source.label(), "vs fg");

        // Theme palette fallback -> "vs theme"
        let theme_readout = evaluate_contrast(
            ColorSpec::Rgb {
                r: 0xcd,
                g: 0xd6,
                b: 0xf4,
            },
            false,
            None,
            None,
            Some(ColorSpec::Rgb {
                r: 0x1e,
                g: 0x1e,
                b: 0x2e,
            }),
        );
        assert_eq!(theme_readout.source, ContrastSource::ThemePalette);
        assert_eq!(theme_readout.source.label(), "vs theme");
        assert!(theme_readout.ratio >= 7.0);
        assert_eq!(theme_readout.grade, ContrastGrade::Aaa);

        // Fully transparent fallback: fg -> assumed dark (#1e1e2e), bg -> assumed light (#cdd6f4)
        let dark_fallback = evaluate_contrast(
            ColorSpec::Rgb {
                r: 0xcd,
                g: 0xd6,
                b: 0xf4,
            },
            false,
            None,
            None,
            None,
        );
        assert_eq!(dark_fallback.source, ContrastSource::AssumedDark);
        assert_eq!(dark_fallback.source.label(), "vs ~dark");
        assert_eq!(dark_fallback.reference_rgb, ASSUMED_DARK_BG_RGB);

        let light_fallback = evaluate_contrast(
            ColorSpec::Rgb {
                r: 0x1e,
                g: 0x1e,
                b: 0x2e,
            },
            true,
            None,
            None,
            None,
        );
        assert_eq!(light_fallback.source, ContrastSource::AssumedLight);
        assert_eq!(light_fallback.source.label(), "vs ~light");
        assert_eq!(light_fallback.reference_rgb, ASSUMED_LIGHT_FG_RGB);
    }

    #[test]
    fn grid256_bijection_covers_all_256_indices_and_navigates_across_bands() {
        let mut seen = [false; 256];
        for idx in 0u8..=255 {
            let coords = grid256_coords(idx);
            assert_eq!(coords, grid256_from_index(idx));
            let roundtrip = grid256_index(coords);
            assert_eq!(roundtrip, idx, "bijection failed for index {idx}");
            seen[usize::from(roundtrip)] = true;

            match idx {
                0..=15 => assert_eq!(coords, Grid256Row::System(idx)),
                16..=231 => match coords {
                    Grid256Row::Cube { row, col } => {
                        assert!(row < 6);
                        assert!(col < 36);
                    }
                    other => panic!("expected Cube for {idx}, got {other:?}"),
                },
                232..=255 => assert_eq!(coords, Grid256Row::Grayscale(idx - 232)),
            }
        }
        assert!(seen.iter().all(|&v| v));

        // Verify exact cube formula spot checks: r = col / 6, b = col % 6, g = row
        assert_eq!(
            grid256_index(Grid256Row::Cube { row: 0, col: 0 }),
            16 // r=0, g=0, b=0
        );
        assert_eq!(
            grid256_index(Grid256Row::Cube { row: 0, col: 30 }),
            196 // r=5, g=0, b=0 -> pure red
        );
        assert_eq!(
            grid256_index(Grid256Row::Cube { row: 5, col: 35 }),
            231 // r=5, g=5, b=5 -> pure white
        );

        // Verify 2D navigation transitions smoothly System -> Cube -> Grayscale and back
        let mut picker = ColorPickerState::default();
        picker.open(
            inspector_fg_target(),
            Some(ColorSpec::Ansi256(0)),
            None,
            ResolvedColorLevel::Ansi256,
        );
        assert_eq!(picker.active_tab, ColorPickerTab::Grid256);
        assert_eq!(picker.grid_cursor, 0);

        picker.move_grid256(1, 0);
        assert_eq!(picker.grid_cursor, 1);
        assert_eq!(picker.staged_color(), Some(ColorSpec::Ansi256(1)));

        // Move down into Cube row 0, then 6 more steps down into Grayscale
        picker.move_grid256(0, 1);
        assert!(matches!(
            grid256_from_index(picker.grid_cursor),
            Grid256Row::Cube { row: 0, .. }
        ));
        picker.move_grid256(0, 6);
        assert!(matches!(
            grid256_from_index(picker.grid_cursor),
            Grid256Row::Grayscale(_)
        ));
        // Clamping at bottom stays in Grayscale
        let gray_idx = picker.grid_cursor;
        picker.move_grid256(0, 2);
        assert_eq!(picker.grid_cursor, gray_idx);
    }

    #[test]
    fn quick_hex_parsing_updates_on_valid_and_preserves_staged_on_invalid() {
        assert_eq!(
            parse_quick_hex("#a6e3a1"),
            Ok(ColorSpec::Rgb {
                r: 0xa6,
                g: 0xe3,
                b: 0xa1,
            })
        );
        assert_eq!(
            parse_quick_hex("  89B4FA  "),
            Ok(ColorSpec::Rgb {
                r: 0x89,
                g: 0xb4,
                b: 0xfa,
            })
        );
        assert!(parse_quick_hex("#xyz").is_err());
        assert!(parse_quick_hex("#12345").is_err());
        assert!(parse_quick_hex("#1234567").is_err());

        let mut picker = ColorPickerState::default();
        let start = ColorSpec::Rgb {
            r: 0x89,
            g: 0xb4,
            b: 0xfa,
        };
        picker.open(
            inspector_fg_target(),
            Some(start),
            None,
            ResolvedColorLevel::Truecolor,
        );

        // Invalid quick-hex retains prior staged color and populates inline error
        picker.begin_hex_input();
        for ch in ['#', 'x', 'y', 'z'] {
            picker.push_hex_char(ch);
        }
        assert!(!picker.commit_hex_input());
        assert!(picker.hex_error.is_some());
        assert!(picker.hex_input_active);
        assert_eq!(picker.staged_color(), Some(start));

        // Valid quick-hex updates staged color, clears error, and resets hsl_dirty
        picker.cancel_hex_input();
        picker.begin_hex_input();
        for ch in ['a', '6', 'e', '3', 'a', '1'] {
            picker.push_hex_char(ch);
        }
        assert!(picker.commit_hex_input());
        assert!(picker.hex_error.is_none());
        assert!(!picker.hex_input_active);
        assert!(!picker.hsl_dirty);
        assert_eq!(
            picker.staged_color(),
            Some(ColorSpec::Rgb {
                r: 0xa6,
                g: 0xe3,
                b: 0xa1,
            })
        );
    }

    #[test]
    fn capability_aware_initial_tab_and_downsampling_readouts() {
        let rgb = ColorSpec::Rgb {
            r: 255,
            g: 85,
            b: 0,
        };
        let ansi = ColorSpec::Ansi256(202);
        let basic = ColorSpec::Basic(BasicColor::Cyan);

        // Basic16 & None default to Swatches regardless of existing color type
        for level in [ResolvedColorLevel::Basic16, ResolvedColorLevel::None] {
            let mut picker = ColorPickerState::default();
            picker.open(inspector_fg_target(), Some(rgb), None, level);
            assert_eq!(picker.active_tab, ColorPickerTab::Swatches);
        }

        // Truecolor & Ansi256 select tab matching the current ColorSpec variant
        let mut picker = ColorPickerState::default();
        picker.open(
            inspector_fg_target(),
            Some(rgb),
            None,
            ResolvedColorLevel::Truecolor,
        );
        assert_eq!(picker.active_tab, ColorPickerTab::Truecolor);

        picker.open(
            inspector_fg_target(),
            Some(ansi),
            None,
            ResolvedColorLevel::Ansi256,
        );
        assert_eq!(picker.active_tab, ColorPickerTab::Grid256);

        picker.open(
            settings_bg_target(),
            Some(basic),
            None,
            ResolvedColorLevel::Truecolor,
        );
        assert_eq!(picker.active_tab, ColorPickerTab::Swatches);
        assert!(picker.target.as_ref().is_some_and(ColorPickerTarget::is_bg));

        // Downsampling notices
        assert_eq!(
            downsampling_notice(Some(rgb), ResolvedColorLevel::Truecolor),
            None
        );
        assert_eq!(
            downsampling_notice(Some(rgb), ResolvedColorLevel::Ansi256),
            Some("↓ 256: 202".to_owned())
        );
        assert_eq!(
            downsampling_notice(Some(rgb), ResolvedColorLevel::Basic16),
            Some("↓ Basic16: BrightRed".to_owned())
        );
        assert_eq!(
            downsampling_notice(Some(basic), ResolvedColorLevel::Basic16),
            None
        );
        assert_eq!(
            downsampling_notice(Some(rgb), ResolvedColorLevel::None),
            Some("NO_COLOR active".to_owned())
        );
        assert_eq!(downsampling_notice(None, ResolvedColorLevel::Basic16), None);

        // Labels
        assert_eq!(format_color_spec_label(None), "Inherit");
        assert_eq!(
            format_color_spec_label(Some(ColorSpec::Basic(BasicColor::BrightCyan))),
            "BrightCyan"
        );
        assert_eq!(
            format_color_spec_label(Some(ColorSpec::Ansi256(196))),
            "ANSI 196"
        );
        assert_eq!(
            format_color_spec_label(Some(ColorSpec::Rgb {
                r: 0x89,
                g: 0xb4,
                b: 0xfa
            })),
            "#89b4fa"
        );
    }

    #[test]
    fn swatches_include_theme_palette_and_support_2d_navigation_and_inherit() {
        let palette = ThemePalette {
            fg: Some(ColorSpec::Rgb {
                r: 0xcd,
                g: 0xd6,
                b: 0xf4,
            }),
            bg: Some(ColorSpec::Rgb {
                r: 0x1e,
                g: 0x1e,
                b: 0x2e,
            }),
            info: Some(ColorSpec::Rgb {
                r: 0x89,
                g: 0xb4,
                b: 0xfa,
            }),
            ..ThemePalette::default()
        };

        let mut picker = ColorPickerState::default();
        picker.open(
            inspector_fg_target(),
            None,
            Some(&palette),
            ResolvedColorLevel::Truecolor,
        );
        assert_eq!(picker.active_tab, ColorPickerTab::Swatches);
        assert_eq!(picker.swatch_groups.len(), 4);
        assert_eq!(picker.swatch_groups[0].title, "Active Theme Palette");
        assert_eq!(picker.swatch_groups[0].items.len(), 3);

        // Move right within Active Theme Palette, then down into Basic 16 Standard
        picker.move_swatch(1, 0);
        assert_eq!(picker.swatch_group_idx, 0);
        assert_eq!(picker.swatch_item_idx, 1);
        assert_eq!(picker.staged_color(), palette.bg);

        picker.move_swatch(0, 1);
        assert_eq!(picker.swatch_group_idx, 1);
        assert_eq!(
            picker.staged_color(),
            Some(ColorSpec::Basic(BasicColor::Red))
        );

        // Inherit clears staged color cleanly
        picker.select_inherit();
        assert_eq!(picker.staged_color(), None);
    }

    #[test]
    fn adaptive_modal_rect_and_mouse_coordinate_mappers_behave_deterministically() {
        // middle_area.height >= 12 anchors inside middle_area (keeping [4] Live Preview uncovered)
        let frame = Rect::new(0, 0, 120, 35);
        let middle = Rect::new(0, 1, 120, 26);
        let rect = compute_picker_modal_rect(frame, middle);
        assert!(rect.x >= middle.x && rect.right() <= middle.right());
        assert!(rect.y >= middle.y && rect.bottom() <= middle.bottom());
        assert_eq!(rect.width, 84);
        assert_eq!(rect.height, 20);

        // middle_area.height < 12 (40x12) expands across frame_area
        let small_frame = Rect::new(0, 0, 40, 12);
        let small_middle = Rect::new(0, 1, 40, 6);
        let small_rect = compute_picker_modal_rect(small_frame, small_middle);
        assert_eq!(small_rect, Rect::new(0, 0, 40, 12));

        // S×L canvas linear click mapping
        let canvas = Rect::new(10, 5, 21, 11);
        assert_eq!(map_sl_canvas_click(canvas, 9, 5), None);
        assert_eq!(map_sl_canvas_click(canvas, 10, 5), Some((0.0, 100.0)));
        assert_eq!(map_sl_canvas_click(canvas, 30, 15), Some((100.0, 0.0)));
        assert_eq!(map_sl_canvas_click(canvas, 20, 10), Some((50.0, 50.0)));

        // Hue slider linear click mapping
        let hue_bar = Rect::new(10, 16, 36, 1);
        assert_eq!(map_hue_slider_click(hue_bar, 10, 15), None);
        assert_eq!(map_hue_slider_click(hue_bar, 10, 16), Some(0.0));
        let mid_h = map_hue_slider_click(hue_bar, 28, 16).expect("mid hue");
        assert!((mid_h - 180.0).abs() < 1e-3);
    }

    #[test]
    fn headless_modal_renderer_covers_all_tabs_hit_rects_downsampling_and_viewports() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        use crate::config::{ColorLevel, Config, ConfigStatus};
        use crate::render::RenderOptions;
        use crate::tui::render_workbench_frame;

        let viewports = [(160, 45), (120, 35), (80, 24), (60, 20), (40, 12)];
        for (w, h) in viewports {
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

            for tab in ColorPickerTab::ALL {
                app.color_picker.set_tab(tab);
                let mut terminal = Terminal::new(TestBackend::new(w, h)).expect("TestBackend");
                terminal
                    .draw(|f| render_workbench_frame(f, &mut app))
                    .expect("draw picker frame");

                let rects = &app.color_picker.layout_rects;
                assert!(rects.window_rect.width > 0 && rects.window_rect.height > 0);
                assert!(rects.close_button_rect.width > 0);
                assert!(rects.apply_rect.width > 0);
                assert!(rects.inherit_rect.width > 0);
                assert!(rects.cancel_rect.width > 0);
                assert!(rects.hex_trigger_rect.width > 0);

                let buf = terminal.backend().buffer();
                // Rounded corners on modal frame
                assert_eq!(
                    buf[(rects.window_rect.x, rects.window_rect.y)].symbol(),
                    "╭"
                );
                assert_eq!(
                    buf[(rects.window_rect.right() - 1, rects.window_rect.y)].symbol(),
                    "╮"
                );
                assert_eq!(
                    buf[(rects.window_rect.x, rects.window_rect.bottom() - 1)].symbol(),
                    "╰"
                );
                assert_eq!(
                    buf[(
                        rects.window_rect.right() - 1,
                        rects.window_rect.bottom() - 1
                    )]
                        .symbol(),
                    "╯"
                );

                match tab {
                    ColorPickerTab::Swatches => {
                        assert!(!rects.swatch_rects.is_empty());
                    }
                    ColorPickerTab::Grid256 => {
                        assert!(!rects.grid_cell_rects.is_empty());
                        let cube_cell = rects
                            .grid_cell_rects
                            .iter()
                            .find(|(idx, _)| (16..=231).contains(idx))
                            .expect("cube cell rect");
                        let inner_w = rects.window_rect.width.saturating_sub(2);
                        if inner_w >= 78 {
                            assert_eq!(cube_cell.1.width, 2, "expected 2-cell cube at {w}x{h}");
                        } else {
                            assert_eq!(cube_cell.1.width, 1, "expected 1-cell cube at {w}x{h}");
                        }
                    }
                    ColorPickerTab::Truecolor => {
                        assert!(rects.sl_canvas_rect.width > 0);
                        assert!(rects.sl_canvas_rect.height > 0);
                        assert!(rects.hue_slider_rect.width > 0);
                    }
                }
            }
        }

        // Verify Basic16 and None (NO_COLOR) downsampling notices render in the modal footer.
        for (level, expected_text) in [
            (ColorLevel::Basic16, "↓ Basic16:"),
            (ColorLevel::None, "NO_COLOR active"),
        ] {
            let mut cfg = Config::default();
            cfg.globals.color_level = level;
            let mut app = WorkbenchApp::new(
                cfg,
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
                    r: 255,
                    g: 85,
                    b: 0,
                }),
            );
            let mut terminal = Terminal::new(TestBackend::new(120, 35)).expect("TestBackend");
            terminal
                .draw(|f| render_workbench_frame(f, &mut app))
                .expect("draw");
            let buf = terminal.backend().buffer();
            let text: String = (0..buf.area.height)
                .map(|y| {
                    (0..buf.area.width)
                        .map(|x| buf[(x, y)].symbol())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n");
            assert!(
                text.contains(expected_text),
                "expected footer to contain {expected_text:?} for {level:?}"
            );
            assert!(
                text.contains("Aa "),
                "expected WCAG contrast badge in footer"
            );
        }
    }

    #[test]
    fn color_picker_nerd_font_caps_active_tab_and_all_swatch_chips_with_parity() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        use crate::config::{Config, ConfigStatus, NerdFontMode};
        use crate::render::RenderOptions;
        use crate::tui::render_workbench_frame;

        let mut cfg = Config::default();
        cfg.globals.nerd_font = NerdFontMode::Off;
        let mut app = WorkbenchApp::new(
            cfg,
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
            Some(ColorSpec::Basic(BasicColor::Cyan)),
        );
        app.color_picker.set_tab(ColorPickerTab::Swatches);

        let mut term_off = Terminal::new(TestBackend::new(120, 35)).expect("TestBackend");
        term_off
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw off");
        let off_tabs = app.color_picker.layout_rects.tab_rects;
        let off_swatches = app.color_picker.layout_rects.swatch_rects.clone();
        assert!(!off_swatches.is_empty());
        let off_buf = term_off.backend().buffer();
        let modal_off = app.color_picker.layout_rects.window_rect;
        let off_modal_text: String = (modal_off.y..modal_off.bottom())
            .map(|y| {
                (modal_off.x..modal_off.right())
                    .map(|x| off_buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<String>();
        assert!(!off_modal_text.contains('\u{e0b6}'));
        assert!(!off_modal_text.contains('\u{e0b4}'));

        app.config.globals.nerd_font = NerdFontMode::On;
        app.open_color_picker(
            ColorPickerTarget::Settings {
                slot: GlobalColorSlot::Fg,
                title: "Global Foreground".to_owned(),
            },
            Some(ColorSpec::Basic(BasicColor::Cyan)),
        );
        app.color_picker.set_tab(ColorPickerTab::Swatches);
        let mut term_on = Terminal::new(TestBackend::new(120, 35)).expect("TestBackend");
        term_on
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw on");
        let on_tabs = app.color_picker.layout_rects.tab_rects;
        let on_swatches = app.color_picker.layout_rects.swatch_rects.clone();
        assert_eq!(on_tabs, off_tabs);
        assert_eq!(on_swatches, off_swatches);

        let buf = term_on.backend().buffer();
        // Active tab (`Swatches`) has tight rounded caps; inactive tabs do not.
        let (_, sw_tab_r) = on_tabs[0];
        assert_eq!(buf[(sw_tab_r.x, sw_tab_r.y)].symbol(), "\u{e0b6}");
        assert_eq!(buf[(sw_tab_r.right() - 1, sw_tab_r.y)].symbol(), "\u{e0b4}");
        let (_, g256_tab_r) = on_tabs[1];
        assert_eq!(buf[(g256_tab_r.x, g256_tab_r.y)].symbol(), " ");
        assert_eq!(buf[(g256_tab_r.right() - 1, g256_tab_r.y)].symbol(), " ");

        // Every swatch chip (both selected Cyan and unselected DarkGray) has tight rounded caps.
        let mut saw_cyan_cap = false;
        let mut saw_darkgray_cap = false;
        for &(_, _, chip_r) in &on_swatches {
            assert_eq!(buf[(chip_r.x, chip_r.y)].symbol(), "\u{e0b6}");
            assert_eq!(buf[(chip_r.right() - 1, chip_r.y)].symbol(), "\u{e0b4}");
            match buf[(chip_r.x, chip_r.y)].fg {
                Color::Cyan => saw_cyan_cap = true,
                Color::DarkGray => saw_darkgray_cap = true,
                _ => {}
            }
        }
        assert!(saw_cyan_cap, "expected active Cyan capped swatch");
        assert!(
            saw_darkgray_cap,
            "expected unselected DarkGray capped swatch"
        );
    }
}
