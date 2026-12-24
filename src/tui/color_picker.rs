//! Pure color math, WCAG 2.1 contrast engine, and 3-tab Visual Color Picker state machine.
//!
//! This module is intentionally free of Ratatui rendering and event-loop coupling so all color
//! conversions, contrast calculations, xterm-256 coordinate bijections, hex parsing, and cursor
//! navigation remain deterministic and directly unit-testable.

use crate::config::{BasicColor, ColorSpec, ThemePalette};
use crate::render::color::{ResolvedColorLevel, ansi256_to_rgb, downsample_color, rgb_to_ansi256};
use crate::tui::app::GlobalColorSlot;
use crate::tui::inspector::{BASIC_COLORS, ColorSlot};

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
    let (reference_rgb, source) =
        resolve_reference_color(editing_bg, explicit_opposite, global_opposite, theme_opposite);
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
pub fn downsampling_notice(
    staged: Option<ColorSpec>,
    level: ResolvedColorLevel,
) -> Option<String> {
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

    /// Closes the modal and clears transient hex input state.
    pub fn close(&mut self) {
        self.open = false;
        self.target = None;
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
        assert_eq!(
            downsampling_notice(None, ResolvedColorLevel::Basic16),
            None
        );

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
        assert_eq!(picker.staged_color(), Some(ColorSpec::Basic(BasicColor::Red)));

        // Inherit clears staged color cleanly
        picker.select_inherit();
        assert_eq!(picker.staged_color(), None);
    }
}
