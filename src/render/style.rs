//! Widget/global style cascade resolution and adjacent merge boundary helpers.

use crate::config::{
    CapJoinMode, CapsuleFillMode, ColorSpec, GlobalConfig, MergeMode, PaddingSpec, ThemePalette,
    WidgetInstance,
};
use crate::render::color::{ResolvedColorLevel, format_styled_text};
use crate::widgets::{OutputSpan, RenderedSegment, Severity, SpanRole, WidgetCategory};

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

/// Neutral elevated surface background used in capsule mode when no palette `surface` is set.
pub const DEFAULT_CAPSULE_SURFACE_BG: ColorSpec = ColorSpec::Ansi256(237);

/// Neutral alternate surface background used on odd chained capsule segments when no palette
/// `surface_alt` is set.
pub const DEFAULT_CAPSULE_SURFACE_ALT_BG: ColorSpec = ColorSpec::Ansi256(239);

/// Semantic widget and segment context supplied to palette-aware style resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpanStyleContext<'a> {
    /// Canonical or custom widget type identifier (e.g., `"git_status"`).
    pub widget_type: &'a str,
    /// Registry category for the widget when known.
    pub category: Option<WidgetCategory>,
    /// Semantic severity emitted by the widget's [`RenderedSegment`].
    pub severity: Severity,
    /// Whether capsule-mode surface resolution is active for this widget slot.
    pub capsule_active: bool,
    /// Whether to prefer `palette.surface_alt` / [`DEFAULT_CAPSULE_SURFACE_ALT_BG`] (used on odd
    /// segments in chained Powerline runs).
    pub alt_surface: bool,
}

impl<'a> SpanStyleContext<'a> {
    /// Creates a [`SpanStyleContext`] for resolving widget and span palette styles.
    #[must_use]
    pub const fn new(
        widget_type: &'a str,
        category: Option<WidgetCategory>,
        severity: Severity,
    ) -> Self {
        Self {
            widget_type,
            category,
            severity,
            capsule_active: false,
            alt_surface: false,
        }
    }

    /// Configures capsule-mode surface resolution and optional alternate surface selection.
    #[must_use]
    pub const fn with_capsule_surface(mut self, active: bool, alt_surface: bool) -> Self {
        self.capsule_active = active;
        self.alt_surface = alt_surface;
        self
    }
}

/// Returns `true` when capsule surface fill mode is active for `globals` and `has_solid_cap`.
///
/// Capsule mode activates when `cap_join == CapJoinMode::Chained`, `capsule_fill ==
/// CapsuleFillMode::On`, or `capsule_fill == CapsuleFillMode::Auto` with `has_solid_cap == true`.
#[must_use]
pub const fn is_capsule_mode_active(globals: &GlobalConfig, has_solid_cap: bool) -> bool {
    if matches!(globals.cap_join, CapJoinMode::Chained) {
        return true;
    }
    match globals.capsule_fill {
        CapsuleFillMode::On => true,
        CapsuleFillMode::Off => false,
        CapsuleFillMode::Auto => has_solid_cap,
    }
}

/// Returns the outer status bar background color used for pill-cap blending.
///
/// Resolves to `palette.bg` when `globals.use_theme_bg` is enabled; otherwise `None`
/// (transparent terminal surface). Intentionally ignores `globals.bg` so widgets tinted
/// with `globals.bg` on a transparent bar still render distinct pill caps.
#[must_use]
pub const fn outer_bar_bg(globals: &GlobalConfig) -> Option<ColorSpec> {
    if !globals.use_theme_bg {
        return None;
    }
    match globals.palette {
        Some(ref palette) => palette.bg,
        None => None,
    }
}

fn palette_widget_or_category_accent(
    palette: &ThemePalette,
    ctx: SpanStyleContext<'_>,
) -> Option<ColorSpec> {
    palette.widgets.get(ctx.widget_type).copied().or_else(|| {
        ctx.category
            .and_then(|c| palette.categories.get(c.id()).copied())
    })
}

const fn palette_severity_color(palette: &ThemePalette, severity: Severity) -> Option<ColorSpec> {
    match severity {
        Severity::Normal => None,
        Severity::Info => palette.info,
        Severity::Success => palette.success,
        Severity::Warning => palette.warning,
        Severity::Critical => palette.critical,
    }
}

fn palette_primary_fg(palette: &ThemePalette, ctx: SpanStyleContext<'_>) -> Option<ColorSpec> {
    palette_severity_color(palette, ctx.severity)
        .or_else(|| palette_widget_or_category_accent(palette, ctx))
        .or(palette.fg)
}

/// Resolves element background color for `instance` under `globals` and `inherited`.
///
/// - When `capsule_active` is `true`:
///   `instance.bg` -> (`globals.inherit_colors` ? `inherited.bg` : `None`) -> `globals.bg` ->
///   `palette.surface` (or `palette.surface_alt.or(palette.surface)` when `alt_surface`) ->
///   [`DEFAULT_CAPSULE_SURFACE_BG`] (or [`DEFAULT_CAPSULE_SURFACE_ALT_BG`] when `alt_surface`).
/// - When `capsule_active` is `false` (legacy mode):
///   `instance.bg` -> (`globals.inherit_colors` ? `inherited.bg` : `None`) ->
///   `outer_bar_bg(globals)` -> `globals.bg`.
#[must_use]
pub fn resolve_element_bg(
    instance: &WidgetInstance,
    globals: &GlobalConfig,
    inherited: InheritedColors,
    capsule_active: bool,
    alt_surface: bool,
) -> Option<ColorSpec> {
    if !capsule_active {
        return instance
            .bg
            .or_else(|| globals.inherit_colors.then_some(inherited.bg).flatten())
            .or_else(|| outer_bar_bg(globals))
            .or(globals.bg);
    }

    let palette_surface = globals.palette.as_ref().and_then(|palette| {
        if alt_surface {
            palette.surface_alt.or(palette.surface)
        } else {
            palette.surface
        }
    });
    let default_surface = if alt_surface {
        DEFAULT_CAPSULE_SURFACE_ALT_BG
    } else {
        DEFAULT_CAPSULE_SURFACE_BG
    };

    instance
        .bg
        .or_else(|| globals.inherit_colors.then_some(inherited.bg).flatten())
        .or(globals.bg)
        .or(palette_surface)
        .or(Some(default_surface))
}

/// Resolves the base [`ResolvedStyle`] for a widget container using palette `ctx`
/// (used for widget padding).
///
/// Precedence:
/// - `fg`: `instance.fg` -> (`globals.inherit_colors` ? `inherited.fg` : `None`) ->
///   `globals.palette` (`severity` -> `widgets[widget_type]` -> `categories[category]` -> `palette.fg`) -> `globals.fg`
/// - `bg`: `instance.bg` -> (`globals.inherit_colors` ? `inherited.bg` : `None`) ->
///   (`globals.use_theme_bg` ? `palette.bg` : `None`) -> `globals.bg`
/// - `bold`: `instance.bold` -> `globals.global_bold`
/// - `dim`: `instance.dim` -> `false`
#[must_use]
pub fn resolve_widget_base_style_with_context(
    instance: &WidgetInstance,
    globals: &GlobalConfig,
    inherited: InheritedColors,
    ctx: SpanStyleContext<'_>,
) -> ResolvedStyle {
    let fg = instance
        .fg
        .or_else(|| globals.inherit_colors.then_some(inherited.fg).flatten())
        .or_else(|| {
            globals
                .palette
                .as_ref()
                .and_then(|p| palette_primary_fg(p, ctx))
        })
        .or(globals.fg);
    let bg = resolve_element_bg(
        instance,
        globals,
        inherited,
        ctx.capsule_active,
        ctx.alt_surface,
    );
    let bold = instance.bold.unwrap_or(globals.global_bold);
    let dim = instance.dim.unwrap_or(false);

    ResolvedStyle { fg, bg, bold, dim }
}

/// Resolves the base [`ResolvedStyle`] for a widget container (used for widget padding).
///
/// Delegates to [`resolve_widget_base_style_with_context`] with `category: None` and
/// `Severity::Normal`.
#[must_use]
pub fn resolve_widget_base_style(
    instance: &WidgetInstance,
    globals: &GlobalConfig,
    inherited: InheritedColors,
) -> ResolvedStyle {
    resolve_widget_base_style_with_context(
        instance,
        globals,
        inherited,
        SpanStyleContext::new(&instance.widget_type, None, Severity::Normal),
    )
}

/// Resolves the final [`ResolvedStyle`] for a single [`OutputSpan`] inside `instance` using
/// palette `ctx`.
///
/// Precedence:
/// - `fg`: `instance.fg` -> (`globals.inherit_colors` ? `inherited.fg` : `None`) -> `span.fg_hint` ->
///   `globals.palette` (`Muted`/`Paren` -> `palette.muted -> palette.fg`;
///   `Label` -> `palette.muted -> widget/category accent -> palette.fg`;
///   `Icon`/`Value`/`Normal` -> elevated `severity` -> `widgets[widget_type]` ->
///   `categories[category]` -> `palette.fg`) -> `globals.fg`
/// - `bg`: `instance.bg` -> (`globals.inherit_colors` ? `inherited.bg` : `None`) ->
///   (`globals.use_theme_bg` ? `palette.bg` : `None`) -> `globals.bg`
/// - `bold`: `instance.bold` -> `span.bold_hint` -> `globals.global_bold`
/// - `dim`: `instance.dim == Some(false)` forces `false`; `Some(true)` forces `true`;
///   otherwise enabled for `SpanRole::Paren` with `dim_parens == Some(true)`,
///   `span.dim_hint == Some(true)`, or `SpanRole::Muted` when `span.dim_hint != Some(false)`.
#[must_use]
pub fn resolve_span_style_with_context(
    span: &OutputSpan,
    instance: &WidgetInstance,
    globals: &GlobalConfig,
    inherited: InheritedColors,
    ctx: SpanStyleContext<'_>,
) -> ResolvedStyle {
    let fg = instance
        .fg
        .or_else(|| globals.inherit_colors.then_some(inherited.fg).flatten())
        .or(span.fg_hint)
        .or_else(|| {
            globals
                .palette
                .as_ref()
                .and_then(|palette| match span.role {
                    SpanRole::Muted | SpanRole::Paren => palette.muted.or(palette.fg),
                    SpanRole::Label => palette
                        .muted
                        .or_else(|| palette_widget_or_category_accent(palette, ctx))
                        .or(palette.fg),
                    SpanRole::Icon | SpanRole::Value | SpanRole::Normal => {
                        palette_primary_fg(palette, ctx)
                    }
                })
        })
        .or(globals.fg);

    let bg = resolve_element_bg(
        instance,
        globals,
        inherited,
        ctx.capsule_active,
        ctx.alt_surface,
    );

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

/// Resolves the final [`ResolvedStyle`] for a single [`OutputSpan`] inside `instance`.
///
/// Delegates to [`resolve_span_style_with_context`] with `category: None` and
/// `Severity::Normal`.
#[must_use]
pub fn resolve_span_style(
    span: &OutputSpan,
    instance: &WidgetInstance,
    globals: &GlobalConfig,
    inherited: InheritedColors,
) -> ResolvedStyle {
    resolve_span_style_with_context(
        span,
        instance,
        globals,
        inherited,
        SpanStyleContext::new(&instance.widget_type, None, Severity::Normal),
    )
}

/// Resolves the [`ResolvedStyle`] applied to default line separators derived from `globals`,
/// isolating separator background strictly to `outer_bar_bg(globals)` when `capsule_mode` is
/// active while preserving legacy `outer_bar_bg(globals).or(globals.bg)` when inactive.
#[must_use]
pub fn resolve_separator_style_for_capsule_mode(
    globals: &GlobalConfig,
    capsule_mode: bool,
) -> ResolvedStyle {
    let fg = globals
        .palette
        .as_ref()
        .and_then(|p| p.separator.or(p.muted).or(p.fg))
        .or(globals.fg);
    let bg = if capsule_mode {
        outer_bar_bg(globals)
    } else {
        outer_bar_bg(globals).or(globals.bg)
    };

    ResolvedStyle {
        fg,
        bg,
        bold: globals.global_bold,
        dim: false,
    }
}

/// Resolves the [`ResolvedStyle`] applied to default line separators derived from `globals` in
/// legacy (non-capsule) mode.
///
/// Precedence:
/// - `fg`: `palette.separator` -> `palette.muted` -> `palette.fg` -> `globals.fg`
/// - `bg`: (`globals.use_theme_bg` ? `palette.bg` : `None`) -> `globals.bg`
#[must_use]
pub fn resolve_separator_style(globals: &GlobalConfig) -> ResolvedStyle {
    resolve_separator_style_for_capsule_mode(globals, false)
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

    fn sample_palette() -> ThemePalette {
        let mut palette = ThemePalette {
            fg: Some(ColorSpec::Basic(BasicColor::White)),
            bg: Some(ColorSpec::Basic(BasicColor::Black)),
            muted: Some(ColorSpec::Basic(BasicColor::BrightBlack)),
            separator: Some(ColorSpec::Basic(BasicColor::Blue)),
            info: Some(ColorSpec::Basic(BasicColor::Cyan)),
            success: Some(ColorSpec::Basic(BasicColor::Green)),
            warning: Some(ColorSpec::Basic(BasicColor::Yellow)),
            critical: Some(ColorSpec::Basic(BasicColor::Red)),
            ..ThemePalette::default()
        };
        palette.categories.insert(
            WidgetCategory::GitVcs.id().to_owned(),
            ColorSpec::Basic(BasicColor::Magenta),
        );
        palette.widgets.insert(
            "git_status".to_owned(),
            ColorSpec::Basic(BasicColor::BrightMagenta),
        );
        palette
    }

    #[test]
    fn resolve_span_style_with_context_covers_roles_severities_and_accents() {
        let globals = GlobalConfig {
            fg: Some(ColorSpec::Basic(BasicColor::BrightWhite)),
            bg: Some(ColorSpec::Basic(BasicColor::BrightBlack)),
            palette: Some(sample_palette()),
            use_theme_bg: true,
            ..GlobalConfig::default()
        };

        let instance = WidgetInstance::new("git_status");
        let git_ctx =
            SpanStyleContext::new("git_status", Some(WidgetCategory::GitVcs), Severity::Normal);
        let branch_ctx = SpanStyleContext::new(
            "git_worktree",
            Some(WidgetCategory::GitVcs),
            Severity::Normal,
        );
        let unknown_ctx = SpanStyleContext::new("custom_text", None, Severity::Normal);

        // Muted & Paren resolve palette.muted even when widget/category/severity accents exist
        let elevated_ctx = SpanStyleContext::new(
            "git_status",
            Some(WidgetCategory::GitVcs),
            Severity::Critical,
        );
        assert_eq!(
            resolve_span_style_with_context(
                &OutputSpan::muted("m"),
                &instance,
                &globals,
                InheritedColors::default(),
                elevated_ctx,
            )
            .fg,
            Some(ColorSpec::Basic(BasicColor::BrightBlack))
        );
        assert_eq!(
            resolve_span_style_with_context(
                &OutputSpan::paren("("),
                &instance,
                &globals,
                InheritedColors::default(),
                elevated_ctx,
            )
            .fg,
            Some(ColorSpec::Basic(BasicColor::BrightBlack))
        );

        // Label resolves palette.muted first, then falls back to widget/category accent -> palette.fg
        assert_eq!(
            resolve_span_style_with_context(
                &OutputSpan::label("ctx"),
                &instance,
                &globals,
                InheritedColors::default(),
                git_ctx,
            )
            .fg,
            Some(ColorSpec::Basic(BasicColor::BrightBlack))
        );

        let mut no_muted_globals = globals.clone();
        no_muted_globals.palette.as_mut().unwrap().muted = None;
        assert_eq!(
            resolve_span_style_with_context(
                &OutputSpan::label("ctx"),
                &instance,
                &no_muted_globals,
                InheritedColors::default(),
                git_ctx,
            )
            .fg,
            Some(ColorSpec::Basic(BasicColor::BrightMagenta))
        );
        assert_eq!(
            resolve_span_style_with_context(
                &OutputSpan::label("wt"),
                &WidgetInstance::new("git_worktree"),
                &no_muted_globals,
                InheritedColors::default(),
                branch_ctx,
            )
            .fg,
            Some(ColorSpec::Basic(BasicColor::Magenta))
        );
        assert_eq!(
            resolve_span_style_with_context(
                &OutputSpan::label("plain"),
                &WidgetInstance::new("custom_text"),
                &no_muted_globals,
                InheritedColors::default(),
                unknown_ctx,
            )
            .fg,
            Some(ColorSpec::Basic(BasicColor::White))
        );

        // Icon, Value, Normal resolve elevated severity -> widget accent -> category accent -> palette.fg -> globals.fg
        for span in [
            OutputSpan::icon("*"),
            OutputSpan::value("main"),
            OutputSpan::normal("text"),
        ] {
            for (sev, expected) in [
                (Severity::Info, BasicColor::Cyan),
                (Severity::Success, BasicColor::Green),
                (Severity::Warning, BasicColor::Yellow),
                (Severity::Critical, BasicColor::Red),
            ] {
                let sev_ctx =
                    SpanStyleContext::new("git_status", Some(WidgetCategory::GitVcs), sev);
                let resolved = resolve_span_style_with_context(
                    &span,
                    &instance,
                    &globals,
                    InheritedColors::default(),
                    sev_ctx,
                );
                assert_eq!(resolved.fg, Some(ColorSpec::Basic(expected)));
                assert_eq!(resolved.bg, Some(ColorSpec::Basic(BasicColor::Black)));
            }

            // Severity::Normal falls through to widget -> category -> palette.fg
            assert_eq!(
                resolve_span_style_with_context(
                    &span,
                    &instance,
                    &globals,
                    InheritedColors::default(),
                    git_ctx,
                )
                .fg,
                Some(ColorSpec::Basic(BasicColor::BrightMagenta))
            );
            assert_eq!(
                resolve_span_style_with_context(
                    &span,
                    &WidgetInstance::new("git_worktree"),
                    &globals,
                    InheritedColors::default(),
                    branch_ctx,
                )
                .fg,
                Some(ColorSpec::Basic(BasicColor::Magenta))
            );
            assert_eq!(
                resolve_span_style_with_context(
                    &span,
                    &WidgetInstance::new("custom_text"),
                    &globals,
                    InheritedColors::default(),
                    unknown_ctx,
                )
                .fg,
                Some(ColorSpec::Basic(BasicColor::White))
            );
        }
    }

    #[test]
    fn resolve_style_with_context_honors_overrides_use_theme_bg_and_separator_chain() {
        let mut globals = GlobalConfig {
            inherit_colors: true,
            use_theme_bg: false,
            fg: Some(ColorSpec::Basic(BasicColor::BrightWhite)),
            bg: Some(ColorSpec::Basic(BasicColor::BrightBlack)),
            palette: Some(sample_palette()),
            ..GlobalConfig::default()
        };

        let ctx = SpanStyleContext::new(
            "git_status",
            Some(WidgetCategory::GitVcs),
            Severity::Warning,
        );
        let inherited = InheritedColors::new(
            Some(ColorSpec::Basic(BasicColor::BrightCyan)),
            Some(ColorSpec::Basic(BasicColor::BrightBlue)),
        );
        let hinted = OutputSpan::value("main").with_fg(ColorSpec::Basic(BasicColor::BrightGreen));

        // 1. instance.fg/bg > inherited > span.fg_hint > palette > globals
        let mut overridden = WidgetInstance::new("git_status");
        overridden.fg = Some(ColorSpec::Basic(BasicColor::BrightYellow));
        overridden.bg = Some(ColorSpec::Basic(BasicColor::BrightRed));
        let override_style =
            resolve_span_style_with_context(&hinted, &overridden, &globals, inherited, ctx);
        assert_eq!(
            override_style.fg,
            Some(ColorSpec::Basic(BasicColor::BrightYellow))
        );
        assert_eq!(
            override_style.bg,
            Some(ColorSpec::Basic(BasicColor::BrightRed))
        );

        let plain_inst = WidgetInstance::new("git_status");
        let inherited_style =
            resolve_span_style_with_context(&hinted, &plain_inst, &globals, inherited, ctx);
        assert_eq!(
            inherited_style.fg,
            Some(ColorSpec::Basic(BasicColor::BrightCyan))
        );
        assert_eq!(
            inherited_style.bg,
            Some(ColorSpec::Basic(BasicColor::BrightBlue))
        );

        // When inherit_colors = false, span.fg_hint wins over palette; bg skips palette.bg when use_theme_bg = false
        globals.inherit_colors = false;
        let hint_style =
            resolve_span_style_with_context(&hinted, &plain_inst, &globals, inherited, ctx);
        assert_eq!(
            hint_style.fg,
            Some(ColorSpec::Basic(BasicColor::BrightGreen))
        );
        assert_eq!(
            hint_style.bg,
            Some(ColorSpec::Basic(BasicColor::BrightBlack))
        );

        // use_theme_bg = true activates palette.bg for spans, widget base, and separators
        globals.use_theme_bg = true;
        let base_themed = resolve_widget_base_style_with_context(
            &plain_inst,
            &globals,
            InheritedColors::default(),
            ctx,
        );
        assert_eq!(base_themed.fg, Some(ColorSpec::Basic(BasicColor::Yellow)));
        assert_eq!(base_themed.bg, Some(ColorSpec::Basic(BasicColor::Black)));

        // Separator fallback chain: palette.separator -> palette.muted -> palette.fg -> globals.fg
        let sep_full = resolve_separator_style(&globals);
        assert_eq!(sep_full.fg, Some(ColorSpec::Basic(BasicColor::Blue)));
        assert_eq!(sep_full.bg, Some(ColorSpec::Basic(BasicColor::Black)));

        globals.palette.as_mut().unwrap().separator = None;
        assert_eq!(
            resolve_separator_style(&globals).fg,
            Some(ColorSpec::Basic(BasicColor::BrightBlack))
        );

        globals.palette.as_mut().unwrap().muted = None;
        assert_eq!(
            resolve_separator_style(&globals).fg,
            Some(ColorSpec::Basic(BasicColor::White))
        );

        globals.palette.as_mut().unwrap().fg = None;
        assert_eq!(
            resolve_separator_style(&globals).fg,
            Some(ColorSpec::Basic(BasicColor::BrightWhite))
        );

        // With use_theme_bg = false and globals.bg = None, background stays transparent (None)
        globals.use_theme_bg = false;
        globals.bg = None;
        assert_eq!(resolve_separator_style(&globals).bg, None);
        assert_eq!(
            resolve_widget_base_style_with_context(
                &plain_inst,
                &globals,
                InheritedColors::default(),
                ctx,
            )
            .bg,
            None
        );
    }

    #[test]
    fn is_capsule_mode_active_covers_all_join_and_fill_combinations() {
        let mut globals = GlobalConfig::default();
        assert_eq!(globals.capsule_fill, CapsuleFillMode::Auto);
        assert_eq!(globals.cap_join, CapJoinMode::Standalone);
        assert!(!is_capsule_mode_active(&globals, false));
        assert!(is_capsule_mode_active(&globals, true));

        globals.capsule_fill = CapsuleFillMode::On;
        assert!(is_capsule_mode_active(&globals, false));
        assert!(is_capsule_mode_active(&globals, true));

        globals.capsule_fill = CapsuleFillMode::Off;
        assert!(!is_capsule_mode_active(&globals, false));
        assert!(!is_capsule_mode_active(&globals, true));

        // CapJoinMode::Chained always activates capsule mode even if capsule_fill == Off
        globals.cap_join = CapJoinMode::Chained;
        assert!(is_capsule_mode_active(&globals, false));
        assert!(is_capsule_mode_active(&globals, true));
    }

    #[test]
    fn resolve_element_bg_and_separator_isolation_in_capsule_vs_legacy_mode() {
        let palette_bg = ColorSpec::Rgb {
            r: 0x1e,
            g: 0x1e,
            b: 0x2e,
        };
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
        let mut palette = sample_palette();
        palette.bg = Some(palette_bg);
        palette.surface = Some(surface);
        palette.surface_alt = Some(surface_alt);

        let mut globals = GlobalConfig {
            palette: Some(palette),
            use_theme_bg: false,
            ..GlobalConfig::default()
        };
        let inst = WidgetInstance::new("model");
        let inherited = InheritedColors::new(None, Some(ColorSpec::Basic(BasicColor::Blue)));

        // Active capsule mode without globals.bg uses palette.surface / surface_alt
        assert_eq!(
            resolve_element_bg(&inst, &globals, InheritedColors::default(), true, false),
            Some(surface)
        );
        assert_eq!(
            resolve_element_bg(&inst, &globals, InheritedColors::default(), true, true),
            Some(surface_alt)
        );

        // Even with use_theme_bg = true, globals.bg wins for element bodies in capsule mode,
        // while separators stay isolated strictly on outer_bar_bg (palette.bg).
        globals.use_theme_bg = true;
        globals.bg = Some(ColorSpec::Basic(BasicColor::Magenta));
        assert_eq!(
            resolve_element_bg(&inst, &globals, InheritedColors::default(), true, false),
            Some(ColorSpec::Basic(BasicColor::Magenta))
        );
        assert_eq!(
            resolve_separator_style_for_capsule_mode(&globals, true).bg,
            Some(palette_bg)
        );

        // With use_theme_bg = false and globals.bg set, capsule separators stay transparent (None)
        // whereas legacy separators still inherit globals.bg.
        globals.use_theme_bg = false;
        assert_eq!(
            resolve_separator_style_for_capsule_mode(&globals, true).bg,
            None
        );
        assert_eq!(
            resolve_separator_style_for_capsule_mode(&globals, false).bg,
            Some(ColorSpec::Basic(BasicColor::Magenta))
        );

        // Precedence: instance.bg > inherited.bg (when inherit_colors) > globals.bg > palette.surface
        globals.inherit_colors = true;
        assert_eq!(
            resolve_element_bg(&inst, &globals, inherited, true, false),
            Some(ColorSpec::Basic(BasicColor::Blue))
        );
        let mut explicit_inst = inst.clone();
        explicit_inst.bg = Some(ColorSpec::Basic(BasicColor::Cyan));
        assert_eq!(
            resolve_element_bg(&explicit_inst, &globals, inherited, true, false),
            Some(ColorSpec::Basic(BasicColor::Cyan))
        );

        // Partial palette with surface only falls back alt_surface -> surface
        let partial_globals = GlobalConfig {
            palette: Some(ThemePalette {
                surface: Some(surface),
                ..ThemePalette::default()
            }),
            ..GlobalConfig::default()
        };
        assert_eq!(
            resolve_element_bg(
                &inst,
                &partial_globals,
                InheritedColors::default(),
                true,
                true
            ),
            Some(surface)
        );

        // No palette -> neutral Ansi256(237) / Ansi256(239) fallback
        let bare_globals = GlobalConfig::default();
        assert_eq!(
            resolve_element_bg(
                &inst,
                &bare_globals,
                InheritedColors::default(),
                true,
                false
            ),
            Some(DEFAULT_CAPSULE_SURFACE_BG)
        );
        assert_eq!(
            resolve_element_bg(&inst, &bare_globals, InheritedColors::default(), true, true),
            Some(DEFAULT_CAPSULE_SURFACE_ALT_BG)
        );

        // SpanStyleContext::with_capsule_surface flows through widget base and span style resolution
        let base_ctx = SpanStyleContext::new("model", None, Severity::Normal);
        assert!(!base_ctx.capsule_active);
        assert!(!base_ctx.alt_surface);
        let capsule_ctx = base_ctx.with_capsule_surface(true, true);
        assert!(capsule_ctx.capsule_active);
        assert!(capsule_ctx.alt_surface);

        let span = OutputSpan::value("sonnet");
        let palette_globals = GlobalConfig {
            palette: globals.palette.clone(),
            use_theme_bg: true,
            ..GlobalConfig::default()
        };
        assert_eq!(
            resolve_widget_base_style_with_context(
                &inst,
                &palette_globals,
                InheritedColors::default(),
                capsule_ctx,
            )
            .bg,
            Some(surface_alt)
        );
        assert_eq!(
            resolve_span_style_with_context(
                &span,
                &inst,
                &palette_globals,
                InheritedColors::default(),
                capsule_ctx,
            )
            .bg,
            Some(surface_alt)
        );
    }
}
