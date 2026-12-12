//! Widget/global style cascade resolution and adjacent merge boundary helpers.

use crate::config::{ColorSpec, GlobalConfig, MergeMode, PaddingSpec, WidgetInstance};
use crate::render::color::{ResolvedColorLevel, format_styled_text};
use crate::widgets::{OutputSpan, RenderedSegment, SpanRole};

/// Fully resolved terminal cell style for a span, padding run, or separator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ResolvedStyle {
    /// Resolved foreground color before `ColorLevel` downsampling.
    pub fg: Option<ColorSpec>,
    /// Resolved background color before `ColorLevel` downsampling.
    pub bg: Option<ColorSpec>,
    /// Whether the bold attribute (`SGR 1`) is enabled.
    pub bold: bool,
    /// Whether the dim/faint attribute (`SGR 2`) is enabled.
    pub dim: bool,
}

impl ResolvedStyle {
    /// Empty unstyled default (`fg: None, bg: None, bold: false, dim: false`).
    pub const NONE: Self = Self {
        fg: None,
        bg: None,
        bold: false,
        dim: false,
    };

    /// Formats `text` with this resolved style and optional OSC 8 `hyperlink` at `level`.
    #[must_use]
    pub fn format_text(
        self,
        text: &str,
        hyperlink: Option<&str>,
        level: ResolvedColorLevel,
    ) -> String {
        format_styled_text(
            text, self.fg, self.bg, self.bold, self.dim, hyperlink, level,
        )
    }
}

/// Colors propagated from the preceding visible widget when `globals.inherit_colors` is enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InheritedColors {
    /// Inherited foreground color.
    pub fg: Option<ColorSpec>,
    /// Inherited background color.
    pub bg: Option<ColorSpec>,
}

impl InheritedColors {
    /// Creates an [`InheritedColors`] state with explicit foreground and background colors.
    #[must_use]
    pub const fn new(fg: Option<ColorSpec>, bg: Option<ColorSpec>) -> Self {
        Self { fg, bg }
    }

    /// Computes the next [`InheritedColors`] after evaluating a visible widget slot.
    ///
    /// Returns [`InheritedColors::default()`] when `globals.inherit_colors` is `false`.
    #[must_use]
    pub fn advance(
        self,
        instance: &WidgetInstance,
        segment: Option<&RenderedSegment>,
        globals: &GlobalConfig,
    ) -> Self {
        if !globals.inherit_colors {
            return Self::default();
        }

        let fg = instance
            .fg
            .or(self.fg)
            .or_else(|| segment.and_then(|seg| seg.spans.iter().find_map(|s| s.fg_hint)));
        let bg = instance.bg.or(self.bg);

        Self { fg, bg }
    }
}

/// Effective left/right cell padding around a widget slot after merge-boundary stripping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct EffectivePadding {
    /// Leading space cells before the widget's spans.
    pub left: u8,
    /// Trailing space cells after the widget's spans.
    pub right: u8,
}

impl EffectivePadding {
    /// Creates an [`EffectivePadding`] with explicit left and right cell counts.
    #[must_use]
    pub const fn new(left: u8, right: u8) -> Self {
        Self { left, right }
    }

    /// Total padding cells (`left + right`).
    #[must_use]
    pub const fn total(self) -> usize {
        self.left as usize + self.right as usize
    }
}

impl From<PaddingSpec> for EffectivePadding {
    fn from(spec: PaddingSpec) -> Self {
        Self {
            left: spec.left,
            right: spec.right,
        }
    }
}

/// Resolves the base [`ResolvedStyle`] for a widget container (used for widget padding).
#[must_use]
pub const fn resolve_widget_base_style(
    instance: &WidgetInstance,
    globals: &GlobalConfig,
    inherited: InheritedColors,
) -> ResolvedStyle {
    let fg = match instance.fg {
        Some(color) => Some(color),
        None => match (globals.inherit_colors, inherited.fg) {
            (true, Some(color)) => Some(color),
            _ => globals.fg,
        },
    };
    let bg = match instance.bg {
        Some(color) => Some(color),
        None => match (globals.inherit_colors, inherited.bg) {
            (true, Some(color)) => Some(color),
            _ => globals.bg,
        },
    };
    let bold = match instance.bold {
        Some(value) => value,
        None => globals.global_bold,
    };
    let dim = match instance.dim {
        Some(value) => value,
        None => false,
    };

    ResolvedStyle { fg, bg, bold, dim }
}

/// Resolves the final [`ResolvedStyle`] for a single [`OutputSpan`] inside `instance`.
///
/// Precedence:
/// - `fg`: `instance.fg` -> (`globals.inherit_colors` ? `inherited.fg` : `None`) -> `span.fg_hint` -> `globals.fg`
/// - `bg`: `instance.bg` -> (`globals.inherit_colors` ? `inherited.bg` : `None`) -> `globals.bg`
/// - `bold`: `instance.bold` -> `span.bold_hint` -> `globals.global_bold`
/// - `dim`: `instance.dim == Some(false)` forces `false`; `Some(true)` forces `true`;
///   otherwise enabled for `SpanRole::Paren` with `dim_parens == Some(true)`,
///   `span.dim_hint == Some(true)`, or `SpanRole::Muted` when `span.dim_hint != Some(false)`.
#[must_use]
pub fn resolve_span_style(
    span: &OutputSpan,
    instance: &WidgetInstance,
    globals: &GlobalConfig,
    inherited: InheritedColors,
) -> ResolvedStyle {
    let fg = instance
        .fg
        .or_else(|| globals.inherit_colors.then_some(inherited.fg).flatten())
        .or(span.fg_hint)
        .or(globals.fg);

    let bg = instance
        .bg
        .or_else(|| globals.inherit_colors.then_some(inherited.bg).flatten())
        .or(globals.bg);

    let bold = instance
        .bold
        .or(span.bold_hint)
        .unwrap_or(globals.global_bold);

    let dim = match instance.dim {
        Some(false) => false,
        Some(true) => true,
        None => {
            (span.role == SpanRole::Paren && instance.dim_parens == Some(true))
                || span.dim_hint == Some(true)
                || (span.role == SpanRole::Muted && span.dim_hint != Some(false))
        }
    };

    ResolvedStyle { fg, bg, bold, dim }
}

/// Resolves the [`ResolvedStyle`] applied to default line separators derived from `globals`.
#[must_use]
pub const fn resolve_separator_style(globals: &GlobalConfig) -> ResolvedStyle {
    ResolvedStyle {
        fg: globals.fg,
        bg: globals.bg,
        bold: globals.global_bold,
        dim: false,
    }
}

/// Returns the effective [`MergeMode`] for `instance`, defaulting to [`MergeMode::Off`].
#[must_use]
pub const fn effective_merge_mode(instance: &WidgetInstance) -> MergeMode {
    match instance.merge {
        Some(mode) => mode,
        None => MergeMode::Off,
    }
}

/// Returns `true` when `mode` suppresses the inter-widget separator before the merging widget.
#[must_use]
pub const fn suppresses_separator(mode: MergeMode) -> bool {
    matches!(mode, MergeMode::Merge | MergeMode::MergeNoPadding)
}

/// Computes effective cell padding for a widget slot given its merge boundaries.
///
/// - [`MergeMode::Off`] and [`MergeMode::Merge`] preserve inner padding.
/// - [`MergeMode::MergeNoPadding`] zeroes padding on the touching boundary (`left` when this
///   slot merges with its predecessor; `right` when the next slot merges into this slot).
#[must_use]
pub const fn resolve_slot_padding(
    default_padding: PaddingSpec,
    merged_with_prev: MergeMode,
    next_merges_into_this: MergeMode,
) -> EffectivePadding {
    let left = match merged_with_prev {
        MergeMode::MergeNoPadding => 0,
        MergeMode::Off | MergeMode::Merge => default_padding.left,
    };
    let right = match next_merges_into_this {
        MergeMode::MergeNoPadding => 0,
        MergeMode::Off | MergeMode::Merge => default_padding.right,
    };
    EffectivePadding { left, right }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::BasicColor;

    #[test]
    fn resolve_span_style_respects_precedence_dim_parens_and_high_contrast_suppression() {
        let globals = GlobalConfig {
            inherit_colors: true,
            global_bold: true,
            fg: Some(ColorSpec::Basic(BasicColor::White)),
            bg: Some(ColorSpec::Basic(BasicColor::Black)),
            ..GlobalConfig::default()
        };

        let inherited = InheritedColors::new(
            Some(ColorSpec::Basic(BasicColor::Cyan)),
            Some(ColorSpec::Basic(BasicColor::Blue)),
        );

        let value_span = OutputSpan::value("main")
            .with_fg(ColorSpec::Basic(BasicColor::Yellow))
            .with_bold(false);
        let paren_span = OutputSpan::paren("(");
        let muted_span = OutputSpan::muted("cached");
        let unmuted_span = OutputSpan::muted("plain").with_dim(false);

        let mut instance = WidgetInstance::new("git_status");
        instance.dim_parens = Some(true);

        // Inherited colors win over span fg_hint & globals; instance.bold=None allows span.bold_hint=false
        let value_style = resolve_span_style(&value_span, &instance, &globals, inherited);
        assert_eq!(
            value_style,
            ResolvedStyle {
                fg: Some(ColorSpec::Basic(BasicColor::Cyan)),
                bg: Some(ColorSpec::Basic(BasicColor::Blue)),
                bold: false,
                dim: false,
            }
        );

        // dim_parens dims Paren spans without dimming Value spans
        let paren_style = resolve_span_style(&paren_span, &instance, &globals, inherited);
        assert!(paren_style.dim);
        assert!(paren_style.bold);

        // Muted role dims by default unless suppressed
        let muted_style = resolve_span_style(&muted_span, &instance, &globals, inherited);
        assert!(muted_style.dim);
        let unmuted_style = resolve_span_style(&unmuted_span, &instance, &globals, inherited);
        assert!(!unmuted_style.dim);

        // Explicit widget overrides win over inherited, hints, and globals; dim: Some(false) suppresses all dim
        instance.fg = Some(ColorSpec::Basic(BasicColor::BrightGreen));
        instance.bg = Some(ColorSpec::Basic(BasicColor::Magenta));
        instance.bold = Some(true);
        instance.dim = Some(false);

        let override_paren = resolve_span_style(&paren_span, &instance, &globals, inherited);
        assert_eq!(
            override_paren,
            ResolvedStyle {
                fg: Some(ColorSpec::Basic(BasicColor::BrightGreen)),
                bg: Some(ColorSpec::Basic(BasicColor::Magenta)),
                bold: true,
                dim: false,
            }
        );
        let override_muted = resolve_span_style(&muted_span, &instance, &globals, inherited);
        assert!(!override_muted.dim);
    }

    #[test]
    fn resolve_span_style_uses_hint_then_globals_when_inherit_colors_disabled() {
        let globals = GlobalConfig {
            inherit_colors: false,
            global_bold: false,
            fg: Some(ColorSpec::Basic(BasicColor::White)),
            bg: None,
            ..GlobalConfig::default()
        };
        let inherited = InheritedColors::new(Some(ColorSpec::Basic(BasicColor::Red)), None);
        let instance = WidgetInstance::new("model");

        let hinted = OutputSpan::value("claude").with_fg(ColorSpec::Basic(BasicColor::Cyan));
        assert_eq!(
            resolve_span_style(&hinted, &instance, &globals, inherited).fg,
            Some(ColorSpec::Basic(BasicColor::Cyan))
        );

        let unhinted = OutputSpan::normal("text");
        assert_eq!(
            resolve_span_style(&unhinted, &instance, &globals, inherited).fg,
            Some(ColorSpec::Basic(BasicColor::White))
        );
    }

    #[test]
    fn inherited_colors_advance_and_widget_base_and_separator_styles_work() {
        let globals = GlobalConfig {
            inherit_colors: true,
            global_bold: true,
            fg: Some(ColorSpec::Basic(BasicColor::BrightWhite)),
            bg: Some(ColorSpec::Basic(BasicColor::Black)),
            ..GlobalConfig::default()
        };

        let mut w1 = WidgetInstance::new("agent_state");
        w1.fg = Some(ColorSpec::Basic(BasicColor::BrightCyan));
        let next = InheritedColors::default().advance(&w1, None, &globals);
        assert_eq!(
            next,
            InheritedColors::new(Some(ColorSpec::Basic(BasicColor::BrightCyan)), None)
        );

        let w2 = WidgetInstance::new("cwd");
        let base2 = resolve_widget_base_style(&w2, &globals, next);
        assert_eq!(
            base2,
            ResolvedStyle {
                fg: Some(ColorSpec::Basic(BasicColor::BrightCyan)),
                bg: Some(ColorSpec::Basic(BasicColor::Black)),
                bold: true,
                dim: false,
            }
        );

        let sep = resolve_separator_style(&globals);
        assert_eq!(
            sep,
            ResolvedStyle {
                fg: Some(ColorSpec::Basic(BasicColor::BrightWhite)),
                bg: Some(ColorSpec::Basic(BasicColor::Black)),
                bold: true,
                dim: false,
            }
        );
    }

    #[test]
    fn merge_mode_and_slot_padding_rules_match_spec() {
        let mut inst = WidgetInstance::new("git_status");
        assert_eq!(effective_merge_mode(&inst), MergeMode::Off);
        assert!(!suppresses_separator(MergeMode::Off));
        assert!(suppresses_separator(MergeMode::Merge));
        assert!(suppresses_separator(MergeMode::MergeNoPadding));

        inst.merge = Some(MergeMode::MergeNoPadding);
        assert_eq!(effective_merge_mode(&inst), MergeMode::MergeNoPadding);

        let pad = PaddingSpec::new(1, 2);
        assert_eq!(
            resolve_slot_padding(pad, MergeMode::Off, MergeMode::Off),
            EffectivePadding::new(1, 2)
        );
        assert_eq!(
            resolve_slot_padding(pad, MergeMode::Merge, MergeMode::Merge),
            EffectivePadding::new(1, 2)
        );
        assert_eq!(
            resolve_slot_padding(pad, MergeMode::MergeNoPadding, MergeMode::Off),
            EffectivePadding::new(0, 2)
        );
        assert_eq!(
            resolve_slot_padding(pad, MergeMode::Off, MergeMode::MergeNoPadding),
            EffectivePadding::new(1, 0)
        );
        assert_eq!(
            resolve_slot_padding(pad, MergeMode::MergeNoPadding, MergeMode::MergeNoPadding),
            EffectivePadding::new(0, 0)
        );
        assert_eq!(EffectivePadding::from(pad).total(), 3);
    }
}
