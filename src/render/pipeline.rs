//! Structured render IR, injectable options, and minimal v2 extension seams.

use crate::config::{ColorLevel, ColorSpec, Config, GlobalConfig, NerdFontMode, WidgetInstance};
use crate::ingest::RenderContext;
use crate::render::caps::{degrade_separator_for_nerd_font_off, sanitize_symbol};
use crate::render::color::{ColorEnv, ResolvedColorLevel, format_styled_text, resolve_color_level};
use crate::render::nerd_font::detect_nerd_font_cached;
use crate::render::style::{
    InheritedColors, ResolvedStyle, outer_bar_bg, resolve_separator_style_for_capsule_mode,
    resolve_span_style,
};
use crate::render::width::display_width_plain;
use crate::widgets::RenderedSegment;

/// Pure, injectable rendering options controlling width resolution, color depth, and `~` paths.
///
/// [`RenderOptions::default()`] performs zero process-environment reads so tests remain
/// deterministic regardless of shell `NO_COLOR`, `COLORTERM`, `TERM`, `COLUMNS`, or `HOME`.
/// Use [`RenderOptions::from_env()`] in CLI/production entrypoints to snapshot the host environment.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenderOptions {
    /// Explicit terminal column width override (highest precedence).
    pub terminal_width_override: Option<usize>,
    /// Explicit color capability ceiling override.
    pub color_level_override: Option<ColorLevel>,
    /// Optional environment snapshot used when resolving [`ColorLevel::Auto`].
    pub color_env: Option<ColorEnv>,
    /// Optional home directory override used by `cwd` for `~` abbreviation.
    pub home_dir: Option<String>,
    /// Optional `COLUMNS` environment value used as lowest-precedence bounded width fallback.
    pub columns_env: Option<String>,
    /// Explicit override forcing Nerd Font default widget icons on (`Some(true)`) or off
    /// (`Some(false)`), superseding `globals.nerd_font`.
    pub nerd_font_override: Option<bool>,
    /// Host OS Nerd Font detection result used when `globals.nerd_font == NerdFontMode::Auto`.
    /// `None` in [`RenderOptions::default()`] (resolving `Auto` to `false` deterministically).
    pub nerd_font_detected: Option<bool>,
    /// Opt-in workbench Edit mode rendering: exposes clickable expanding `flex_spacer` guides,
    /// dimmed hidden-widget ghost chips, and dimmed explicit `separator` chips with genuine
    /// [`WidgetHitSpan`]s. Defaults to `false` (preserving piped CLI output untouched).
    pub edit_mode: bool,
}

impl RenderOptions {
    /// Snapshots `NO_COLOR`, `COLORTERM`, `TERM`, `COLUMNS`, `HOME`/`USERPROFILE`, and cached host
    /// Nerd Font availability from the current process environment.
    #[must_use]
    pub fn from_env() -> Self {
        let home_dir = read_non_empty_env("HOME").or_else(|| read_non_empty_env("USERPROFILE"));
        Self {
            terminal_width_override: None,
            color_level_override: None,
            color_env: Some(ColorEnv::from_env()),
            home_dir,
            columns_env: std::env::var("COLUMNS").ok(),
            nerd_font_override: None,
            nerd_font_detected: Some(detect_nerd_font_cached()),
            edit_mode: false,
        }
    }

    /// Sets an explicit terminal column width override.
    #[must_use]
    pub const fn with_terminal_width(mut self, width: usize) -> Self {
        self.terminal_width_override = Some(width);
        self
    }

    /// Sets an explicit color capability override.
    #[must_use]
    pub const fn with_color_level(mut self, level: ColorLevel) -> Self {
        self.color_level_override = Some(level);
        self
    }

    /// Injects a deterministic [`ColorEnv`] snapshot for [`ColorLevel::Auto`] resolution.
    #[must_use]
    pub fn with_color_env(mut self, env: ColorEnv) -> Self {
        self.color_env = Some(env);
        self
    }

    /// Sets an explicit home directory override for `cwd` `~` abbreviation.
    #[must_use]
    pub fn with_home_dir(mut self, home_dir: impl Into<String>) -> Self {
        self.home_dir = Some(home_dir.into());
        self
    }

    /// Injects a `COLUMNS` environment string for fallback width resolution.
    #[must_use]
    pub fn with_columns_env(mut self, columns: impl Into<String>) -> Self {
        self.columns_env = Some(columns.into());
        self
    }

    /// Sets an explicit Nerd Font override, superseding `globals.nerd_font`.
    #[must_use]
    pub const fn with_nerd_font(mut self, enabled: bool) -> Self {
        self.nerd_font_override = Some(enabled);
        self
    }

    /// Injects the host Nerd Font detection result used by [`NerdFontMode::Auto`].
    #[must_use]
    pub const fn with_nerd_font_detected(mut self, detected: bool) -> Self {
        self.nerd_font_detected = Some(detected);
        self
    }

    /// Enables or disables workbench Edit mode placeholder rendering.
    #[must_use]
    pub const fn with_edit_mode(mut self, enabled: bool) -> Self {
        self.edit_mode = enabled;
        self
    }

    /// Resolves effective terminal width in precedence order:
    /// `terminal_width_override` -> `ctx.payload.terminal_width` -> positive `columns_env` -> `None`.
    #[must_use]
    pub fn resolve_terminal_width(&self, ctx: &RenderContext) -> Option<usize> {
        self.terminal_width_override
            .or(ctx.payload.terminal_width)
            .or_else(|| self.columns_env.as_deref().and_then(parse_positive_columns))
    }

    /// Resolves the effective [`ResolvedColorLevel`] from `color_level_override`, `globals`, and
    /// `color_env` (defaulting to an empty [`ColorEnv`] when `color_env` is `None`).
    #[must_use]
    pub fn resolve_color_level(&self, globals: &GlobalConfig) -> ResolvedColorLevel {
        let requested = self.color_level_override.unwrap_or(globals.color_level);
        match self.color_env.as_ref() {
            Some(env) => resolve_color_level(requested, env),
            None => resolve_color_level(requested, &ColorEnv::default()),
        }
    }

    /// Resolves whether default Nerd Font widget icons should be emitted for `globals`.
    ///
    /// Precedence: `nerd_font_override` -> `globals.nerd_font` (`On => true`, `Off => false`,
    /// `Auto => nerd_font_detected.unwrap_or(false)`).
    #[must_use]
    pub const fn resolve_nerd_font(&self, globals: &GlobalConfig) -> bool {
        if let Some(override_val) = self.nerd_font_override {
            return override_val;
        }
        match globals.nerd_font {
            NerdFontMode::On => true,
            NerdFontMode::Off => false,
            NerdFontMode::Auto => match self.nerd_font_detected {
                Some(detected) => detected,
                None => false,
            },
        }
    }
}

fn read_non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .filter(|value| !value.trim().is_empty())
}

fn parse_positive_columns(raw: &str) -> Option<usize> {
    raw.trim().parse::<usize>().ok().filter(|&cols| cols > 0)
}

/// Escape-free styled text run occupying a contiguous half-open column range `[start_col, end_col)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledRun {
    /// Visible UTF-8 text without raw ANSI SGR or OSC 8 escape sequences.
    pub text: String,
    /// Resolved foreground color before `ColorLevel` downsampling.
    pub fg: Option<ColorSpec>,
    /// Resolved background color before `ColorLevel` downsampling.
    pub bg: Option<ColorSpec>,
    /// Whether SGR bold is enabled for this run.
    pub bold: bool,
    /// Whether SGR dim is enabled for this run.
    pub dim: bool,
    /// Optional sanitized OSC 8 hyperlink URL.
    pub hyperlink: Option<String>,
    /// Original index in `config.lines[line_index].widgets` when this run belongs to a widget
    /// (including its padding), or `None` for separators and flex spacers.
    pub widget_index: Option<usize>,
    /// Inclusive starting column on the rendered line.
    pub start_col: usize,
    /// Exclusive ending column on the rendered line.
    pub end_col: usize,
}

impl StyledRun {
    /// Creates a [`StyledRun`] from a [`ResolvedStyle`]; column bounds are populated during
    /// [`RenderedLine::reconcile_runs`].
    #[must_use]
    pub fn from_style(
        text: impl Into<String>,
        style: ResolvedStyle,
        hyperlink: Option<String>,
        widget_index: Option<usize>,
    ) -> Self {
        Self {
            text: text.into(),
            fg: style.fg,
            bg: style.bg,
            bold: style.bold,
            dim: style.dim,
            hyperlink,
            widget_index,
            start_col: 0,
            end_col: 0,
        }
    }

    /// Returns the [`ResolvedStyle`] associated with this run.
    #[must_use]
    pub const fn style(&self) -> ResolvedStyle {
        ResolvedStyle {
            fg: self.fg,
            bg: self.bg,
            bold: self.bold,
            dim: self.dim,
        }
    }

    /// Returns the column span width (`end_col - start_col`).
    #[must_use]
    pub const fn width(&self) -> usize {
        self.end_col.saturating_sub(self.start_col)
    }
}

/// Mouse-hit-testable bounding span for a surviving content widget (including its padding).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetHitSpan {
    /// Zero-based line index inside [`RenderedStatusLine::lines`].
    pub line_index: usize,
    /// Original zero-based widget index inside `config.lines[line_index].widgets`.
    pub widget_index: usize,
    /// Optional stable widget instance identifier from config.
    pub widget_id: Option<String>,
    /// Canonical or custom widget type identifier (`WidgetInstance.widget_type`).
    pub widget_type: String,
    /// Inclusive starting column (covering leading padding + content).
    pub start_col: usize,
    /// Exclusive ending column (covering content + trailing padding).
    pub end_col: usize,
    /// `true` when this widget was shortened during narrow-terminal Stage 3 truncation.
    pub truncated: bool,
    /// `true` when this widget rendered merged onto its immediate surviving predecessor.
    pub merged_with_prev: bool,
}

impl WidgetHitSpan {
    /// Returns `true` if `col` falls inside `[start_col, end_col)`.
    #[must_use]
    pub const fn contains_col(&self, col: usize) -> bool {
        col >= self.start_col && col < self.end_col
    }

    /// Returns the horizontal cell width of this widget span (`end_col - start_col`).
    #[must_use]
    pub const fn width(&self) -> usize {
        self.end_col.saturating_sub(self.start_col)
    }
}

/// Single laid-out status bar line containing both serialized ANSI/plain strings and structured IR.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenderedLine {
    /// Zero-based line index corresponding to `config.lines[line_index]`.
    pub line_index: usize,
    /// ANSI + OSC 8 serialized output ready for terminal emission.
    pub ansi: String,
    /// Escape-free visible text matching `strip_ansi(&ansi)`.
    pub plain: String,
    /// Measured terminal cell width of this line.
    pub display_width: usize,
    /// Monotonically tiled style runs covering `[0, display_width)`.
    pub styled_runs: Vec<StyledRun>,
    /// Hit-testable bounding spans for surviving content widgets (excluding separators/flex gaps).
    pub widget_spans: Vec<WidgetHitSpan>,
}

impl RenderedLine {
    /// Constructs an empty [`RenderedLine`] at `line_index`.
    #[must_use]
    pub fn empty(line_index: usize) -> Self {
        Self {
            line_index,
            ..Self::default()
        }
    }

    /// Returns the [`WidgetHitSpan`] covering column `col`, or `None` for separators, flex gaps,
    /// or out-of-bounds columns.
    #[must_use]
    pub fn hit_test(&self, col: usize) -> Option<&WidgetHitSpan> {
        self.widget_spans.iter().find(|span| span.contains_col(col))
    }

    /// Retains non-empty runs, recomputes monotonic `[start_col, end_col)` column bounds, updates
    /// `display_width` and `plain`, and reconciles `widget_spans` from their owned [`StyledRun`]s.
    pub fn reconcile_runs(&mut self) {
        self.styled_runs.retain(|run| !run.text.is_empty());

        let mut cursor = 0usize;
        let mut plain_cap = 0usize;
        for run in &mut self.styled_runs {
            let width = display_width_plain(&run.text);
            run.start_col = cursor;
            cursor += width;
            run.end_col = cursor;
            plain_cap += run.text.len();
        }
        self.display_width = cursor;

        let mut plain = String::with_capacity(plain_cap);
        for run in &self.styled_runs {
            plain.push_str(&run.text);
        }
        self.plain = plain;

        for span in &mut self.widget_spans {
            let mut min_start: Option<usize> = None;
            let mut max_end = 0usize;
            for run in &self.styled_runs {
                if run.widget_index == Some(span.widget_index) {
                    min_start = Some(min_start.map_or(run.start_col, |cur| cur.min(run.start_col)));
                    max_end = max_end.max(run.end_col);
                }
            }
            if let Some(start) = min_start {
                span.start_col = start;
                span.end_col = max_end;
            } else {
                let anchor = span.start_col.min(self.display_width);
                span.start_col = anchor;
                span.end_col = anchor;
            }
        }
    }

    /// Rebuilds [`Self::ansi`] from [`Self::styled_runs`] at `color_level`.
    pub fn serialize_ansi(&mut self, color_level: ResolvedColorLevel) {
        let estimated: usize = self.styled_runs.iter().map(|run| run.text.len() + 24).sum();
        let mut out = String::with_capacity(estimated);
        for run in &self.styled_runs {
            out.push_str(&format_styled_text(
                &run.text,
                run.fg,
                run.bg,
                run.bold,
                run.dim,
                run.hyperlink.as_deref(),
                color_level,
            ));
        }
        self.ansi = out;
    }

    /// Reconciles run bounds, `plain`, `display_width`, and `widget_spans`, then serializes `ansi`
    /// at `color_level`.
    pub fn finalize(&mut self, color_level: ResolvedColorLevel) {
        self.reconcile_runs();
        self.serialize_ansi(color_level);
    }
}

/// Complete multi-line status bar render result.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenderedStatusLine {
    /// Ordered rendered lines matching `config.lines` 1:1.
    pub lines: Vec<RenderedLine>,
}

impl RenderedStatusLine {
    /// Looks up the surviving widget hit span at `(line_index, col)`.
    #[must_use]
    pub fn hit_test(&self, line_index: usize, col: usize) -> Option<&WidgetHitSpan> {
        self.lines
            .get(line_index)
            .and_then(|line| line.hit_test(col))
    }

    /// Joins every line's ANSI + OSC 8 string with `"\n"`.
    #[must_use]
    pub fn to_ansi_string(&self) -> String {
        let mut out = String::new();
        for (idx, line) in self.lines.iter().enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            out.push_str(&line.ansi);
        }
        out
    }

    /// Joins every line's escape-free plain text with `"\n"`.
    #[must_use]
    pub fn to_plain_string(&self) -> String {
        let mut out = String::new();
        for (idx, line) in self.lines.iter().enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            out.push_str(&line.plain);
        }
        out
    }
}

/// Post-layout hook invoked across all [`RenderedLine`]s before final ANSI serialization.
///
/// Reserved for v2 features such as multi-cell RGB gradients (`E4`) and cross-line Powerline
/// column alignment (`E8`).
pub trait RenderPostProcessor: Send + Sync {
    /// Mutates laid-out lines (such as recoloring or padding [`RenderedLine::styled_runs`]) prior
    /// to final [`RenderedLine::finalize`] reconciliation and ANSI emission.
    fn process(&self, config: &Config, lines: &mut [RenderedLine]);
}

/// Default v1 [`RenderPostProcessor`] that leaves laid-out lines unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NoopPostProcessor;

impl RenderPostProcessor for NoopPostProcessor {
    fn process(&self, _config: &Config, _lines: &mut [RenderedLine]) {}
}

/// Context passed to [`SeparatorRenderer::render_separator`] for an adjacent content widget pair.
#[derive(Debug, Clone, Copy)]
pub struct SeparatorSlotContext<'a> {
    /// Zero-based index of the line being composed.
    pub line_index: usize,
    /// Global configuration defaults.
    pub globals: &'a GlobalConfig,
    /// Original widget index of an explicit `separator` widget at this boundary, if present.
    pub explicit_widget_index: Option<usize>,
    /// Instance configuration of the explicit `separator` widget, if present.
    pub explicit_instance: Option<&'a WidgetInstance>,
    /// Rendered segment of the explicit `separator` widget, if present.
    pub explicit_segment: Option<&'a RenderedSegment>,
    /// Original widget index of the surviving content widget immediately to the left.
    pub left_widget_index: usize,
    /// Configuration of the surviving content widget immediately to the left.
    pub left_instance: &'a WidgetInstance,
    /// Resolved base style of the left content widget.
    pub left_style: ResolvedStyle,
    /// Original widget index of the surviving content widget immediately to the right.
    pub right_widget_index: usize,
    /// Configuration of the surviving content widget immediately to the right.
    pub right_instance: &'a WidgetInstance,
    /// Resolved base style of the right content widget.
    pub right_style: ResolvedStyle,
    /// Whether Nerd Font PUA glyphs are enabled for this render pass.
    pub nerd_font: bool,
    /// Whether capsule surface fill mode is active on the current line (isolating separator
    /// backgrounds strictly to `outer_bar_bg` rather than inheriting `globals.bg`).
    pub capsule_mode: bool,
}

/// Resolved separator text and terminal style emitted between two adjacent content widgets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSeparator {
    /// Escape-free visible text of the separator.
    pub text: String,
    /// Terminal style applied to [`Self::text`].
    pub style: ResolvedStyle,
}

impl ResolvedSeparator {
    /// Creates a [`ResolvedSeparator`] with `text` and `style`.
    #[must_use]
    pub fn new(text: impl Into<String>, style: ResolvedStyle) -> Self {
        Self {
            text: text.into(),
            style,
        }
    }
}

/// Strategy resolving separator text and style between adjacent non-merged content widgets.
///
/// Defaults to [`StandardSeparatorRenderer`] in v1; v2 Powerline (`E8`) swaps in directional
/// glyph and background-bridging separators through this seam.
pub trait SeparatorRenderer: Send + Sync {
    /// Resolves the separator to render at `ctx`, or `None` if no separator should be inserted.
    fn render_separator(&self, ctx: &SeparatorSlotContext<'_>) -> Option<ResolvedSeparator>;
}

/// Default v1 [`SeparatorRenderer`] honoring explicit `separator` widgets and
/// `globals.default_separator`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StandardSeparatorRenderer;

fn format_separator_text(raw: &str, nerd_font: bool) -> Option<String> {
    let text = if nerd_font {
        sanitize_symbol(raw)
    } else {
        degrade_separator_for_nerd_font_off(raw)
    };
    if text.is_empty() { None } else { Some(text) }
}

impl SeparatorRenderer for StandardSeparatorRenderer {
    fn render_separator(&self, ctx: &SeparatorSlotContext<'_>) -> Option<ResolvedSeparator> {
        if let (Some(segment), Some(instance)) = (ctx.explicit_segment, ctx.explicit_instance) {
            let text = format_separator_text(&segment.plain_text(), ctx.nerd_font)?;
            let style = segment.spans.first().map_or_else(
                || resolve_separator_style_for_capsule_mode(ctx.globals, ctx.capsule_mode),
                |span| {
                    let mut style = resolve_span_style(
                        span,
                        instance,
                        ctx.globals,
                        InheritedColors::default(),
                    );
                    if ctx.capsule_mode && instance.bg.is_none() {
                        style.bg = outer_bar_bg(ctx.globals);
                    }
                    style
                },
            );
            return Some(ResolvedSeparator::new(text, style));
        }

        if let Some(raw_override) = ctx.left_instance.separator.as_deref() {
            let text = format_separator_text(raw_override, ctx.nerd_font)?;
            return Some(ResolvedSeparator::new(
                text,
                resolve_separator_style_for_capsule_mode(ctx.globals, ctx.capsule_mode),
            ));
        }

        let raw_default = ctx.globals.default_separator.as_deref()?;
        let text = format_separator_text(raw_default, ctx.nerd_font)?;
        Some(ResolvedSeparator::new(
            text,
            resolve_separator_style_for_capsule_mode(ctx.globals, ctx.capsule_mode),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::BasicColor;
    use crate::ingest::{PayloadDecodeStatus, StdinPayload};
    use crate::render::width::strip_ansi;
    use crate::widgets::OutputSpan;

    #[test]
    fn render_options_default_is_pure_and_resolves_width_and_color_precedence() {
        let opts = RenderOptions::default();
        assert_eq!(opts.terminal_width_override, None);
        assert_eq!(opts.color_level_override, None);
        assert_eq!(opts.color_env, None);
        assert_eq!(opts.home_dir, None);
        assert_eq!(opts.columns_env, None);
        assert_eq!(opts.nerd_font_override, None);
        assert_eq!(opts.nerd_font_detected, None);
        assert!(!opts.edit_mode);
        assert!(!RenderOptions::from_env().edit_mode);
        assert!(opts.clone().with_edit_mode(true).edit_mode);

        let globals = GlobalConfig::default();
        assert_eq!(
            opts.resolve_color_level(&globals),
            ResolvedColorLevel::Basic16
        );
        assert!(!opts.resolve_nerd_font(&globals));

        let mut ctx = RenderContext::new(
            StdinPayload::default(),
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );
        assert_eq!(opts.resolve_terminal_width(&ctx), None);

        let with_invalid_cols = opts.clone().with_columns_env("0");
        assert_eq!(with_invalid_cols.resolve_terminal_width(&ctx), None);

        let with_bad_cols = opts.clone().with_columns_env("wide");
        assert_eq!(with_bad_cols.resolve_terminal_width(&ctx), None);

        let with_valid_cols = opts.clone().with_columns_env(" 92 ");
        assert_eq!(with_valid_cols.resolve_terminal_width(&ctx), Some(92));

        ctx.payload.terminal_width = Some(110);
        assert_eq!(with_valid_cols.resolve_terminal_width(&ctx), Some(110));

        let with_override = with_valid_cols.with_terminal_width(40);
        assert_eq!(with_override.resolve_terminal_width(&ctx), Some(40));

        let zero_override = RenderOptions::default().with_terminal_width(0);
        assert_eq!(zero_override.resolve_terminal_width(&ctx), Some(0));

        let truecolor_opts = RenderOptions::default()
            .with_color_env(ColorEnv {
                no_color: None,
                colorterm: Some("truecolor".to_owned()),
                term: Some("xterm-256color".to_owned()),
            })
            .with_color_level(ColorLevel::Ansi256);
        assert_eq!(
            truecolor_opts.resolve_color_level(&globals),
            ResolvedColorLevel::Ansi256
        );
    }

    #[test]
    fn render_options_resolve_nerd_font_precedence() {
        let auto_cfg = GlobalConfig {
            nerd_font: NerdFontMode::Auto,
            ..GlobalConfig::default()
        };
        let on_cfg = GlobalConfig {
            nerd_font: NerdFontMode::On,
            ..GlobalConfig::default()
        };
        let off_cfg = GlobalConfig {
            nerd_font: NerdFontMode::Off,
            ..GlobalConfig::default()
        };

        let pure = RenderOptions::default();
        assert!(!pure.resolve_nerd_font(&auto_cfg));
        assert!(pure.resolve_nerd_font(&on_cfg));
        assert!(!pure.resolve_nerd_font(&off_cfg));

        let detected = RenderOptions::default().with_nerd_font_detected(true);
        assert!(detected.resolve_nerd_font(&auto_cfg));
        assert!(detected.resolve_nerd_font(&on_cfg));
        assert!(!detected.resolve_nerd_font(&off_cfg));

        let force_off = detected.clone().with_nerd_font(false);
        assert!(!force_off.resolve_nerd_font(&auto_cfg));
        assert!(!force_off.resolve_nerd_font(&on_cfg));
        assert!(!force_off.resolve_nerd_font(&off_cfg));

        let force_on = RenderOptions::default()
            .with_nerd_font_detected(false)
            .with_nerd_font(true);
        assert!(force_on.resolve_nerd_font(&auto_cfg));
        assert!(force_on.resolve_nerd_font(&on_cfg));
        assert!(force_on.resolve_nerd_font(&off_cfg));
    }

    #[test]
    fn rendered_line_reconcile_serialize_and_hit_test_stay_synchronized() {
        let mut line = RenderedLine {
            line_index: 0,
            ansi: String::new(),
            plain: String::new(),
            display_width: 0,
            styled_runs: vec![
                StyledRun::from_style(" ", ResolvedStyle::NONE, None, Some(0)),
                StyledRun::from_style(
                    "main",
                    ResolvedStyle {
                        fg: Some(ColorSpec::Basic(BasicColor::Green)),
                        bg: None,
                        bold: true,
                        dim: false,
                    },
                    Some("https://example.com".to_owned()),
                    Some(0),
                ),
                StyledRun::from_style("", ResolvedStyle::NONE, None, Some(0)),
                StyledRun::from_style(" | ", ResolvedStyle::NONE, None, None),
                StyledRun::from_style("ctx", ResolvedStyle::NONE, None, Some(2)),
            ],
            widget_spans: vec![
                WidgetHitSpan {
                    line_index: 0,
                    widget_index: 0,
                    widget_id: Some("git".to_owned()),
                    widget_type: "git_status".to_owned(),
                    start_col: 0,
                    end_col: 0,
                    truncated: false,
                    merged_with_prev: false,
                },
                WidgetHitSpan {
                    line_index: 0,
                    widget_index: 2,
                    widget_id: None,
                    widget_type: "context_window".to_owned(),
                    start_col: 0,
                    end_col: 0,
                    truncated: false,
                    merged_with_prev: false,
                },
            ],
        };

        line.finalize(ResolvedColorLevel::Truecolor);

        assert_eq!(line.plain, " main | ctx");
        assert_eq!(line.display_width, 11);
        assert_eq!(line.styled_runs.len(), 4);
        assert_eq!(
            line.styled_runs
                .iter()
                .map(|r| (r.start_col, r.end_col))
                .collect::<Vec<_>>(),
            vec![(0, 1), (1, 5), (5, 8), (8, 11)]
        );
        assert_eq!(strip_ansi(&line.ansi), " main | ctx");
        assert!(line.ansi.contains("\x1b]8;;https://example.com\x1b\\"));

        let status = RenderedStatusLine { lines: vec![line] };
        assert_eq!(status.to_plain_string(), " main | ctx");
        assert_eq!(status.hit_test(0, 0).unwrap().widget_index, 0);
        assert_eq!(status.hit_test(0, 4).unwrap().widget_index, 0);
        assert!(status.hit_test(0, 5).is_none());
        assert!(status.hit_test(0, 7).is_none());
        assert_eq!(status.hit_test(0, 8).unwrap().widget_index, 2);
        assert_eq!(status.hit_test(0, 10).unwrap().widget_index, 2);
        assert!(status.hit_test(0, 11).is_none());
        assert!(status.hit_test(1, 0).is_none());
    }

    #[test]
    fn standard_separator_renderer_handles_explicit_and_default_separators() {
        let globals = GlobalConfig {
            fg: Some(ColorSpec::Basic(BasicColor::White)),
            global_bold: true,
            default_separator: Some(" | ".to_owned()),
            ..GlobalConfig::default()
        };
        let left = WidgetInstance::new("agent_state");
        let right = WidgetInstance::new("cwd");
        let explicit_inst = WidgetInstance::new("separator");
        let explicit_seg = RenderedSegment::separator(vec![OutputSpan::muted("::")]);

        let default_ctx = SeparatorSlotContext {
            line_index: 0,
            globals: &globals,
            explicit_widget_index: None,
            explicit_instance: None,
            explicit_segment: None,
            left_widget_index: 0,
            left_instance: &left,
            left_style: ResolvedStyle::NONE,
            right_widget_index: 1,
            right_instance: &right,
            right_style: ResolvedStyle::NONE,
            nerd_font: true,
            capsule_mode: false,
        };
        let default_sep = StandardSeparatorRenderer
            .render_separator(&default_ctx)
            .expect("default separator");
        assert_eq!(default_sep.text, " | ");
        assert!(default_sep.style.bold);
        assert!(!default_sep.style.dim);

        let explicit_ctx = SeparatorSlotContext {
            explicit_widget_index: Some(1),
            explicit_instance: Some(&explicit_inst),
            explicit_segment: Some(&explicit_seg),
            right_widget_index: 2,
            ..default_ctx
        };
        let explicit_sep = StandardSeparatorRenderer
            .render_separator(&explicit_ctx)
            .expect("explicit separator");
        assert_eq!(explicit_sep.text, "::");
        assert!(explicit_sep.style.dim);
    }

    #[test]
    fn standard_separator_renderer_enforces_precedence_and_nerd_font_off_degradation() {
        let globals = GlobalConfig {
            default_separator: Some(" \u{e0b9} ".to_owned()),
            ..GlobalConfig::default()
        };
        let right = WidgetInstance::new("cwd");
        let explicit_inst = WidgetInstance::new("separator");

        // 1) left_instance.separator = Some("") suppresses globals.default_separator
        let suppressed_left = WidgetInstance::new("agent_state").with_separator("");
        let suppressed_ctx = SeparatorSlotContext {
            line_index: 0,
            globals: &globals,
            explicit_widget_index: None,
            explicit_instance: None,
            explicit_segment: None,
            left_widget_index: 0,
            left_instance: &suppressed_left,
            left_style: ResolvedStyle::NONE,
            right_widget_index: 1,
            right_instance: &right,
            right_style: ResolvedStyle::NONE,
            nerd_font: true,
            capsule_mode: false,
        };
        assert_eq!(
            StandardSeparatorRenderer.render_separator(&suppressed_ctx),
            None
        );

        // 2) Explicit separator widget supersedes left_instance.separator = Some("")
        let explicit_seg = RenderedSegment::separator(vec![OutputSpan::muted(" \u{e0b1} ")]);
        let explicit_ctx = SeparatorSlotContext {
            explicit_widget_index: Some(1),
            explicit_instance: Some(&explicit_inst),
            explicit_segment: Some(&explicit_seg),
            right_widget_index: 2,
            ..suppressed_ctx
        };
        assert_eq!(
            StandardSeparatorRenderer
                .render_separator(&explicit_ctx)
                .expect("explicit nerd font on")
                .text,
            " \u{e0b1} "
        );
        let explicit_off = StandardSeparatorRenderer
            .render_separator(&SeparatorSlotContext {
                nerd_font: false,
                ..explicit_ctx
            })
            .expect("explicit nerd font off");
        assert_eq!(explicit_off.text, " │ ");

        // 3) left_instance.separator overrides globals.default_separator and degrades when nerd_font == false
        let custom_left =
            WidgetInstance::new("agent_state").with_separator("\x1b[31m \u{e0b5} \x07");
        let custom_on = StandardSeparatorRenderer
            .render_separator(&SeparatorSlotContext {
                left_instance: &custom_left,
                nerd_font: true,
                ..suppressed_ctx
            })
            .expect("custom override on");
        assert_eq!(custom_on.text, " \u{e0b5} ");

        let custom_off = StandardSeparatorRenderer
            .render_separator(&SeparatorSlotContext {
                left_instance: &custom_left,
                nerd_font: false,
                ..suppressed_ctx
            })
            .expect("custom override off");
        assert_eq!(custom_off.text, " · ");

        // 4) Unknown PUA in override degrades to None without falling back to default_separator
        let unknown_pua_left = WidgetInstance::new("agent_state").with_separator("\u{f135}");
        assert_eq!(
            StandardSeparatorRenderer.render_separator(&SeparatorSlotContext {
                left_instance: &unknown_pua_left,
                nerd_font: false,
                ..suppressed_ctx
            }),
            None
        );

        // 5) globals.default_separator degrades when nerd_font == false
        let inherit_left = WidgetInstance::new("agent_state");
        let default_off = StandardSeparatorRenderer
            .render_separator(&SeparatorSlotContext {
                left_instance: &inherit_left,
                nerd_font: false,
                ..suppressed_ctx
            })
            .expect("default degraded");
        assert_eq!(default_off.text, " / ");
    }

    #[test]
    fn standard_separator_renderer_isolates_bg_in_capsule_mode_while_preserving_legacy() {
        use crate::config::ThemePalette;

        let bar_bg = ColorSpec::Rgb {
            r: 0x1e,
            g: 0x1e,
            b: 0x2e,
        };
        let globals = GlobalConfig {
            bg: Some(ColorSpec::Basic(BasicColor::Blue)),
            default_separator: Some(" | ".to_owned()),
            use_theme_bg: false,
            palette: Some(ThemePalette {
                bg: Some(bar_bg),
                ..ThemePalette::default()
            }),
            ..GlobalConfig::default()
        };
        let left = WidgetInstance::new("agent_state");
        let left_override = WidgetInstance::new("agent_state").with_separator(" :: ");
        let right = WidgetInstance::new("cwd");
        let explicit_uncolored = WidgetInstance::new("separator");
        let mut explicit_colored = WidgetInstance::new("separator");
        explicit_colored.bg = Some(ColorSpec::Basic(BasicColor::Magenta));
        let explicit_seg = RenderedSegment::separator(vec![OutputSpan::muted("/")]);

        let base_ctx = SeparatorSlotContext {
            line_index: 0,
            globals: &globals,
            explicit_widget_index: None,
            explicit_instance: None,
            explicit_segment: None,
            left_widget_index: 0,
            left_instance: &left,
            left_style: ResolvedStyle::NONE,
            right_widget_index: 1,
            right_instance: &right,
            right_style: ResolvedStyle::NONE,
            nerd_font: true,
            capsule_mode: false,
        };

        // Legacy mode (capsule_mode = false): default, override, and uncolored explicit inherit globals.bg
        assert_eq!(
            StandardSeparatorRenderer
                .render_separator(&base_ctx)
                .unwrap()
                .style
                .bg,
            Some(ColorSpec::Basic(BasicColor::Blue))
        );
        assert_eq!(
            StandardSeparatorRenderer
                .render_separator(&SeparatorSlotContext {
                    left_instance: &left_override,
                    ..base_ctx
                })
                .unwrap()
                .style
                .bg,
            Some(ColorSpec::Basic(BasicColor::Blue))
        );
        assert_eq!(
            StandardSeparatorRenderer
                .render_separator(&SeparatorSlotContext {
                    explicit_widget_index: Some(1),
                    explicit_instance: Some(&explicit_uncolored),
                    explicit_segment: Some(&explicit_seg),
                    right_widget_index: 2,
                    ..base_ctx
                })
                .unwrap()
                .style
                .bg,
            Some(ColorSpec::Basic(BasicColor::Blue))
        );

        // Capsule mode (capsule_mode = true, use_theme_bg = false): isolated to None (outer_bar_bg),
        // while explicit separator with instance.bg keeps its explicit bg.
        let capsule_ctx = SeparatorSlotContext {
            capsule_mode: true,
            ..base_ctx
        };
        assert_eq!(
            StandardSeparatorRenderer
                .render_separator(&capsule_ctx)
                .unwrap()
                .style
                .bg,
            None
        );
        assert_eq!(
            StandardSeparatorRenderer
                .render_separator(&SeparatorSlotContext {
                    left_instance: &left_override,
                    ..capsule_ctx
                })
                .unwrap()
                .style
                .bg,
            None
        );
        assert_eq!(
            StandardSeparatorRenderer
                .render_separator(&SeparatorSlotContext {
                    explicit_widget_index: Some(1),
                    explicit_instance: Some(&explicit_uncolored),
                    explicit_segment: Some(&explicit_seg),
                    right_widget_index: 2,
                    ..capsule_ctx
                })
                .unwrap()
                .style
                .bg,
            None
        );
        assert_eq!(
            StandardSeparatorRenderer
                .render_separator(&SeparatorSlotContext {
                    explicit_widget_index: Some(1),
                    explicit_instance: Some(&explicit_colored),
                    explicit_segment: Some(&explicit_seg),
                    right_widget_index: 2,
                    ..capsule_ctx
                })
                .unwrap()
                .style
                .bg,
            Some(ColorSpec::Basic(BasicColor::Magenta))
        );

        // Capsule mode with use_theme_bg = true: isolated to palette.bg (outer_bar_bg)
        let mut themed_globals = globals.clone();
        themed_globals.use_theme_bg = true;
        let themed_capsule_ctx = SeparatorSlotContext {
            globals: &themed_globals,
            ..capsule_ctx
        };
        assert_eq!(
            StandardSeparatorRenderer
                .render_separator(&themed_capsule_ctx)
                .unwrap()
                .style
                .bg,
            Some(bar_bg)
        );
        assert_eq!(
            StandardSeparatorRenderer
                .render_separator(&SeparatorSlotContext {
                    explicit_widget_index: Some(1),
                    explicit_instance: Some(&explicit_uncolored),
                    explicit_segment: Some(&explicit_seg),
                    right_widget_index: 2,
                    ..themed_capsule_ctx
                })
                .unwrap()
                .style
                .bg,
            Some(bar_bg)
        );
    }
}
