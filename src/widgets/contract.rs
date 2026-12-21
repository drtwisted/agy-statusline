//! Core widget trait, static descriptor metadata, and escape-free structured output contract.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::config::{ColorSpec, GlobalConfig, HideCondition, WidgetInstance};
use crate::ingest::{DataDemand, RenderContext};
use crate::widgets::format::sanitize_hyperlink_url;
use crate::widgets::options::OptionDescriptor;

/// Logical widget group used by the TUI widget gallery and registry filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetCategory {
    /// Agent execution state, confirmations, activity, subagents, and tasks.
    AgentRuntime,
    /// Cycle mode, sandbox mode, Vim mode, and composite mode indicators.
    ModesControl,
    /// Session identity, conversation title, account, CLI version, and elapsed clock.
    SessionIdentity,
    /// Working directory, terminal width, and host memory metrics.
    WorkspaceHost,
    /// Active LLM model, context window occupancy, and context progress bar.
    ModelContext,
    /// Token counters, model quota buckets, and USD session cost.
    UsageBudget,
    /// Git branch, dirty/diff changes, worktree topology, and remote links.
    GitVcs,
    /// Static text, symbols, separators, flex spacers, and custom hyperlinks.
    LayoutComposition,
}

impl WidgetCategory {
    /// All canonical widget categories in deterministic display order.
    pub const ALL: &[Self] = &[
        Self::AgentRuntime,
        Self::ModesControl,
        Self::SessionIdentity,
        Self::WorkspaceHost,
        Self::ModelContext,
        Self::UsageBudget,
        Self::GitVcs,
        Self::LayoutComposition,
    ];

    /// Stable `snake_case` identifier for this category.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::AgentRuntime => "agent_runtime",
            Self::ModesControl => "modes_control",
            Self::SessionIdentity => "session_identity",
            Self::WorkspaceHost => "workspace_host",
            Self::ModelContext => "model_context",
            Self::UsageBudget => "usage_budget",
            Self::GitVcs => "git_vcs",
            Self::LayoutComposition => "layout_composition",
        }
    }

    /// Human-readable label shown in TUI category headers.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::AgentRuntime => "Agent & Runtime",
            Self::ModesControl => "Modes & Control",
            Self::SessionIdentity => "Session & Identity",
            Self::WorkspaceHost => "Workspace & Host",
            Self::ModelContext => "Model & Context",
            Self::UsageBudget => "Usage & Budget",
            Self::GitVcs => "Git VCS",
            Self::LayoutComposition => "Layout & Composition",
        }
    }
}

impl fmt::Display for WidgetCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

/// Semantic role of a single span inside a [`RenderedSegment`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpanRole {
    /// Standard unstyled or widget-default text.
    #[default]
    Normal,
    /// Leading glyph or symbol icon.
    Icon,
    /// Descriptive label or prefix text.
    Label,
    /// Primary metric or state value.
    Value,
    /// Surrounding parentheses or brackets (subject to `dim_parens`).
    Paren,
    /// Secondary or muted detail text.
    Muted,
}

/// Semantic severity hint attached to a [`RenderedSegment`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Nominal state without special emphasis.
    #[default]
    Normal,
    /// Informational highlight.
    Info,
    /// Healthy or positive state.
    Success,
    /// Elevated attention or threshold warning.
    Warning,
    /// Error or critical threshold state.
    Critical,
}

/// Single escape-free styled text span emitted by a [`Widget`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputSpan {
    /// Visible UTF-8 text without raw ANSI SGR or OSC 8 escape sequences.
    pub text: String,
    /// Semantic role used by Wave 6 styling (`dim_parens`, `minimalist`, etc.).
    pub role: SpanRole,
    /// Optional widget-suggested foreground color hint.
    pub fg_hint: Option<ColorSpec>,
    /// Optional bold style hint.
    pub bold_hint: Option<bool>,
    /// Optional dim style hint.
    pub dim_hint: Option<bool>,
    /// Optional sanitized hyperlink URL for OSC 8 terminal rendering.
    pub hyperlink: Option<String>,
}

impl OutputSpan {
    /// Creates a new span with visible `text` and semantic `role`.
    #[must_use]
    pub fn new(text: impl Into<String>, role: SpanRole) -> Self {
        Self {
            text: text.into(),
            role,
            fg_hint: None,
            bold_hint: None,
            dim_hint: None,
            hyperlink: None,
        }
    }

    /// Creates a [`SpanRole::Normal`] span.
    #[must_use]
    pub fn normal(text: impl Into<String>) -> Self {
        Self::new(text, SpanRole::Normal)
    }

    /// Creates a [`SpanRole::Icon`] span.
    #[must_use]
    pub fn icon(text: impl Into<String>) -> Self {
        Self::new(text, SpanRole::Icon)
    }

    /// Creates a [`SpanRole::Label`] span.
    #[must_use]
    pub fn label(text: impl Into<String>) -> Self {
        Self::new(text, SpanRole::Label)
    }

    /// Creates a [`SpanRole::Value`] span.
    #[must_use]
    pub fn value(text: impl Into<String>) -> Self {
        Self::new(text, SpanRole::Value)
    }

    /// Creates a [`SpanRole::Paren`] span.
    #[must_use]
    pub fn paren(text: impl Into<String>) -> Self {
        Self::new(text, SpanRole::Paren)
    }

    /// Creates a [`SpanRole::Muted`] span.
    #[must_use]
    pub fn muted(text: impl Into<String>) -> Self {
        Self::new(text, SpanRole::Muted)
    }

    /// Attaches a foreground color hint.
    #[must_use]
    pub const fn with_fg(mut self, fg: ColorSpec) -> Self {
        self.fg_hint = Some(fg);
        self
    }

    /// Attaches a bold style hint.
    #[must_use]
    pub const fn with_bold(mut self, bold: bool) -> Self {
        self.bold_hint = Some(bold);
        self
    }

    /// Attaches a dim style hint.
    #[must_use]
    pub const fn with_dim(mut self, dim: bool) -> Self {
        self.dim_hint = Some(dim);
        self
    }

    /// Attaches a sanitized hyperlink URL, stripping ASCII control characters.
    #[must_use]
    pub fn with_hyperlink(mut self, raw_url: &str) -> Self {
        self.hyperlink = sanitize_hyperlink_url(raw_url, false);
        self
    }

    /// Attaches a sanitized `http://`/`https://` hyperlink URL, rejecting other schemes.
    #[must_use]
    pub fn with_http_hyperlink(mut self, raw_url: &str) -> Self {
        self.hyperlink = sanitize_hyperlink_url(raw_url, true);
        self
    }
}

/// Ordered collection of spans produced for a visible widget instance.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenderedSegment {
    /// Ordered visible spans forming this segment.
    pub spans: Vec<OutputSpan>,
    /// Marks this segment as an explicit layout separator (`separator` widget).
    pub is_separator: bool,
    /// Semantic severity hint for downstream status styling.
    pub severity: Severity,
}

impl RenderedSegment {
    /// Creates a visible segment from `spans`.
    #[must_use]
    pub fn new(spans: Vec<OutputSpan>) -> Self {
        Self {
            spans,
            is_separator: false,
            severity: Severity::Normal,
        }
    }

    /// Creates a visible segment containing a single [`SpanRole::Normal`] span.
    #[must_use]
    pub fn from_text(text: impl Into<String>) -> Self {
        Self::new(vec![OutputSpan::normal(text)])
    }

    /// Creates a separator segment (`is_separator = true`).
    #[must_use]
    pub fn separator(spans: Vec<OutputSpan>) -> Self {
        Self {
            spans,
            is_separator: true,
            severity: Severity::Normal,
        }
    }

    /// Sets the semantic severity hint on this segment.
    #[must_use]
    pub const fn with_severity(mut self, severity: Severity) -> Self {
        self.severity = severity;
        self
    }

    /// Returns concatenated visible text across all spans with zero raw escape bytes.
    #[must_use]
    pub fn plain_text(&self) -> String {
        let total_len: usize = self.spans.iter().map(|span| span.text.len()).sum();
        let mut out = String::with_capacity(total_len);
        for span in &self.spans {
            for ch in span.text.chars() {
                if !ch.is_ascii_control() {
                    out.push(ch);
                }
            }
        }
        out
    }

    /// Returns `true` when there are no spans or every span has empty visible text.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.spans.iter().all(|span| span.text.is_empty())
    }
}

/// Escape-free output produced by [`Widget::render`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum WidgetOutput {
    /// Widget suppressed itself due to `E7` hide conditions or missing data.
    #[default]
    Hidden,
    /// Expanding spacer signaling Wave 6 layout to distribute remaining horizontal width.
    FlexSpacer,
    /// Rendered visible spans and segment metadata.
    Visible(RenderedSegment),
}

impl WidgetOutput {
    /// Returns `true` if the output is [`WidgetOutput::Hidden`].
    #[must_use]
    pub const fn is_hidden(&self) -> bool {
        matches!(self, Self::Hidden)
    }

    /// Returns `true` if the output is [`WidgetOutput::FlexSpacer`].
    #[must_use]
    pub const fn is_flex_spacer(&self) -> bool {
        matches!(self, Self::FlexSpacer)
    }

    /// Returns `true` if the output is [`WidgetOutput::Visible`].
    #[must_use]
    pub const fn is_visible(&self) -> bool {
        matches!(self, Self::Visible(_))
    }

    /// Returns the inner [`RenderedSegment`] when [`WidgetOutput::Visible`].
    #[must_use]
    pub const fn as_segment(&self) -> Option<&RenderedSegment> {
        match self {
            Self::Visible(segment) => Some(segment),
            Self::Hidden | Self::FlexSpacer => None,
        }
    }

    /// Extracts clean concatenated visible text, or an empty string for `Hidden`/`FlexSpacer`.
    #[must_use]
    pub fn plain_text(&self) -> String {
        match self {
            Self::Visible(segment) => segment.plain_text(),
            Self::Hidden | Self::FlexSpacer => String::new(),
        }
    }
}

/// Contextual flags and overrides passed during widget evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenderEvalOptions {
    /// `true` when this widget's merge target neighbor evaluated to [`WidgetOutput::Hidden`].
    pub merge_target_hidden: bool,
    /// Optional home directory override used by `cwd` for deterministic `~` abbreviation.
    pub home_dir: Option<String>,
    /// Whether widgets without an explicit `options.icon` should emit their default Nerd Font glyph.
    pub nerd_font: bool,
}

impl RenderEvalOptions {
    /// Creates [`RenderEvalOptions`] with `merge_target_hidden` set explicitly.
    #[must_use]
    pub const fn with_merge_target_hidden(mut self, hidden: bool) -> Self {
        self.merge_target_hidden = hidden;
        self
    }

    /// Sets an explicit home directory override for deterministic `cwd` abbreviation.
    #[must_use]
    pub fn with_home_dir(mut self, home_dir: impl Into<String>) -> Self {
        self.home_dir = Some(home_dir.into());
        self
    }

    /// Enables or disables default Nerd Font widget icons for this evaluation.
    #[must_use]
    pub const fn with_nerd_font(mut self, enabled: bool) -> Self {
        self.nerd_font = enabled;
        self
    }
}

/// Static capability flags describing what rendering/config features a widget honors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WidgetCapabilities {
    /// Honors `raw` / `globals.minimalist` by omitting decorative labels and icons.
    pub supports_raw: bool,
    /// Honors top-level `label` and default prefix label resolution.
    pub supports_label: bool,
    /// Emits [`SpanRole::Paren`] spans that respect `dim_parens`.
    pub supports_dim_parens: bool,
    /// Honors `number_format` (`precise`, `compact`, `whole`, `decimals`).
    pub supports_number_format: bool,
    /// Can attach sanitized OSC 8 hyperlink URLs to spans.
    pub supports_hyperlink: bool,
    /// Acts as a structural layout element (`separator`, `flex_spacer`, etc.).
    pub is_layout_element: bool,
}

impl WidgetCapabilities {
    /// Empty capability set with all flags set to `false`.
    pub const NONE: Self = Self {
        supports_raw: false,
        supports_label: false,
        supports_dim_parens: false,
        supports_number_format: false,
        supports_hyperlink: false,
        is_layout_element: false,
    };
}

/// Static, compile-time-constructible metadata describing a widget type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidgetDescriptor {
    /// Canonical `snake_case` widget type identifier.
    pub id: &'static str,
    /// Human-readable widget name shown in the TUI gallery.
    pub display_name: &'static str,
    /// Concise summary of what the widget displays.
    pub description: &'static str,
    /// Logical category used for gallery grouping and filtering.
    pub category: WidgetCategory,
    /// Search keywords matched case-insensitively by [`crate::widgets::WidgetRegistry::search`].
    pub keywords: &'static [&'static str],
    /// Declarative schema of supported widget options.
    pub options: &'static [OptionDescriptor],
    /// Subset of `E7` [`HideCondition`] variants meaningful for this widget.
    pub supported_hide_conditions: &'static [HideCondition],
    /// Static capability flags.
    pub capabilities: WidgetCapabilities,
}

/// Contract implemented by every built-in and custom v2 widget.
pub trait Widget: Send + Sync {
    /// Returns the static descriptor metadata for this widget type.
    fn descriptor(&self) -> &'static WidgetDescriptor;

    /// Returns the widget's default prefix label for `instance`, or `""` when unlabeled.
    fn default_label(&self, _instance: &WidgetInstance) -> &'static str {
        ""
    }

    /// Returns the widget's default BMP Nerd Font glyph for `instance`, or `None` when iconless.
    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        None
    }

    /// Returns additional collector demands required for `instance` beyond static config rules.
    fn demand(&self, _instance: &WidgetInstance) -> DataDemand {
        DataDemand::default()
    }

    /// Evaluates the widget against `ctx`, `instance`, `globals`, and `eval`.
    fn render(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput;
}

/// Resolves whether a widget instance should render in minimalist/raw mode.
#[must_use]
pub const fn effective_raw(instance: &WidgetInstance, globals: &GlobalConfig) -> bool {
    match instance.raw {
        Some(raw) => raw,
        None => globals.minimalist,
    }
}

/// Strips ASCII control characters and trims whitespace, returning `None` when empty.
fn clean_label_text(raw: &str) -> Option<String> {
    let cleaned: String = raw.chars().filter(|ch| !ch.is_ascii_control()).collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

/// Resolves the effective display label for `instance` on `widget`.
///
/// Enforces `capabilities.supports_label`, suppresses labels under `effective_raw`,
/// checks `instance.label` -> `instance.options["label"]` -> `widget.default_label(instance)`,
/// honors explicit empty/blank overrides without falling back, and strips ASCII control bytes.
#[must_use]
pub fn resolve_widget_label(
    widget: &dyn Widget,
    instance: &WidgetInstance,
    globals: &GlobalConfig,
) -> Option<String> {
    if !widget.descriptor().capabilities.supports_label {
        return None;
    }
    if effective_raw(instance, globals) {
        return None;
    }
    if let Some(raw) = instance.label.as_deref() {
        return clean_label_text(raw);
    }
    if let Some(raw) = instance
        .options
        .get("label")
        .and_then(serde_json::Value::as_str)
    {
        return clean_label_text(raw);
    }
    clean_label_text(widget.default_label(instance))
}

/// Appends [`OutputSpan::label`] and a single `" "` [`OutputSpan::normal`] spacer to `spans`
/// when [`resolve_widget_label`] returns `Some(label)`.
pub fn push_label_prefix(
    widget: &dyn Widget,
    spans: &mut Vec<OutputSpan>,
    instance: &WidgetInstance,
    globals: &GlobalConfig,
) {
    if let Some(label) = resolve_widget_label(widget, instance, globals) {
        spans.push(OutputSpan::label(label));
        spans.push(OutputSpan::normal(" "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::BasicColor;

    #[test]
    fn segment_plain_text_strips_control_bytes_and_preserves_sanitized_hyperlinks() {
        let segment = RenderedSegment::new(vec![
            OutputSpan::icon("🌿").with_fg(ColorSpec::Basic(BasicColor::Green)),
            OutputSpan::normal(" "),
            OutputSpan::value("main\x1b[31m")
                .with_bold(true)
                .with_hyperlink("https://github.com/org/repo\x07\n"),
            OutputSpan::paren(" (2)"),
        ])
        .with_severity(Severity::Info);

        assert_eq!(segment.plain_text(), "🌿 main[31m (2)");
        assert_eq!(
            segment.spans[2].hyperlink.as_deref(),
            Some("https://github.com/org/repo")
        );

        let output = WidgetOutput::Visible(segment);
        assert!(output.is_visible());
        assert!(!output.is_hidden());
        assert!(!output.is_flex_spacer());
        assert_eq!(output.plain_text(), "🌿 main[31m (2)");
    }

    #[test]
    fn hidden_and_flex_spacer_outputs_have_empty_plain_text() {
        assert!(WidgetOutput::Hidden.is_hidden());
        assert_eq!(WidgetOutput::Hidden.plain_text(), "");
        assert!(WidgetOutput::Hidden.as_segment().is_none());

        assert!(WidgetOutput::FlexSpacer.is_flex_spacer());
        assert_eq!(WidgetOutput::FlexSpacer.plain_text(), "");
        assert!(WidgetOutput::FlexSpacer.as_segment().is_none());
    }

    #[test]
    fn effective_raw_prefers_instance_override_over_globals_minimalist() {
        let mut instance = WidgetInstance::new("model");
        let globals_min = GlobalConfig {
            minimalist: true,
            ..GlobalConfig::default()
        };
        assert!(effective_raw(&instance, &globals_min));

        instance.raw = Some(false);
        assert!(!effective_raw(&instance, &globals_min));

        instance.raw = Some(true);
        let globals_rich = GlobalConfig {
            minimalist: false,
            ..GlobalConfig::default()
        };
        assert!(effective_raw(&instance, &globals_rich));
    }

    #[test]
    fn widget_category_all_contains_all_eight_distinct_categories() {
        assert_eq!(WidgetCategory::ALL.len(), 8);
        for cat in WidgetCategory::ALL {
            assert!(!cat.id().is_empty());
            assert!(!cat.display_name().is_empty());
            assert_eq!(cat.to_string(), cat.display_name());
        }
    }

    struct LabelCapableWidget;

    static LABEL_CAPABLE_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
        id: "label_capable_test",
        display_name: "Label Capable",
        description: "Test widget supporting labels.",
        category: WidgetCategory::ModelContext,
        keywords: &[],
        options: &[],
        supported_hide_conditions: &[],
        capabilities: WidgetCapabilities {
            supports_raw: true,
            supports_label: true,
            ..WidgetCapabilities::NONE
        },
    };

    impl Widget for LabelCapableWidget {
        fn descriptor(&self) -> &'static WidgetDescriptor {
            &LABEL_CAPABLE_DESCRIPTOR
        }

        fn default_label(&self, _instance: &WidgetInstance) -> &'static str {
            "ctx"
        }

        fn render(
            &self,
            _ctx: &RenderContext,
            _instance: &WidgetInstance,
            _globals: &GlobalConfig,
            _eval: RenderEvalOptions,
        ) -> WidgetOutput {
            WidgetOutput::Hidden
        }
    }

    struct LabelUnsupportedWidget;

    static LABEL_UNSUPPORTED_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
        id: "label_unsupported_test",
        display_name: "Label Unsupported",
        description: "Test widget not supporting labels.",
        category: WidgetCategory::LayoutComposition,
        keywords: &[],
        options: &[],
        supported_hide_conditions: &[],
        capabilities: WidgetCapabilities::NONE,
    };

    impl Widget for LabelUnsupportedWidget {
        fn descriptor(&self) -> &'static WidgetDescriptor {
            &LABEL_UNSUPPORTED_DESCRIPTOR
        }

        fn default_label(&self, _instance: &WidgetInstance) -> &'static str {
            "ignored"
        }

        fn render(
            &self,
            _ctx: &RenderContext,
            _instance: &WidgetInstance,
            _globals: &GlobalConfig,
            _eval: RenderEvalOptions,
        ) -> WidgetOutput {
            WidgetOutput::Hidden
        }
    }

    #[test]
    fn resolve_widget_label_precedence_empty_hiding_and_prefix_spans() {
        let widget = LabelCapableWidget;
        let globals = GlobalConfig::default();

        // Both unset -> default_label.
        let base = WidgetInstance::new("label_capable_test");
        assert_eq!(
            resolve_widget_label(&widget, &base, &globals).as_deref(),
            Some("ctx")
        );

        let mut spans = Vec::new();
        push_label_prefix(&widget, &mut spans, &base, &globals);
        assert_eq!(
            spans,
            vec![OutputSpan::label("ctx"), OutputSpan::normal(" ")]
        );

        // Non-string options["label"] falls back to default_label.
        let mut non_string_opt = base.clone();
        non_string_opt
            .options
            .insert("label".to_owned(), serde_json::json!(42));
        assert_eq!(
            resolve_widget_label(&widget, &non_string_opt, &globals).as_deref(),
            Some("ctx")
        );

        // instance.label == None + options["label"] == "old" -> "old".
        let mut legacy_opt = base.clone();
        legacy_opt
            .options
            .insert("label".to_owned(), serde_json::json!("old"));
        assert_eq!(
            resolve_widget_label(&widget, &legacy_opt, &globals).as_deref(),
            Some("old")
        );

        // instance.label == None + options["label"] == "" -> None (explicit hide).
        let mut legacy_empty = base.clone();
        legacy_empty
            .options
            .insert("label".to_owned(), serde_json::json!(""));
        assert_eq!(resolve_widget_label(&widget, &legacy_empty, &globals), None);

        // instance.label == Some("C") overrides options["label"].
        let override_top = legacy_opt.clone().with_label("C");
        assert_eq!(
            resolve_widget_label(&widget, &override_top, &globals).as_deref(),
            Some("C")
        );

        // instance.label == Some("") suppresses options["label"] and default_label.
        let explicit_hide = legacy_opt.with_label("");
        assert_eq!(
            resolve_widget_label(&widget, &explicit_hide, &globals),
            None
        );
        let mut no_spans = Vec::new();
        push_label_prefix(&widget, &mut no_spans, &explicit_hide, &globals);
        assert!(no_spans.is_empty());
    }

    #[test]
    fn resolve_widget_label_respects_raw_mode_and_supports_label_capability() {
        let capable = LabelCapableWidget;
        let unsupported = LabelUnsupportedWidget;
        let instance = WidgetInstance::new("label_capable_test").with_label("C");

        let mut raw_instance = instance.clone();
        raw_instance.raw = Some(true);
        assert_eq!(
            resolve_widget_label(&capable, &raw_instance, &GlobalConfig::default()),
            None
        );

        let minimalist_globals = GlobalConfig {
            minimalist: true,
            ..GlobalConfig::default()
        };
        assert_eq!(
            resolve_widget_label(&capable, &instance, &minimalist_globals),
            None
        );

        let mut raw_false_instance = instance.clone();
        raw_false_instance.raw = Some(false);
        assert_eq!(
            resolve_widget_label(&capable, &raw_false_instance, &minimalist_globals).as_deref(),
            Some("C")
        );

        let mut unsupported_instance =
            WidgetInstance::new("label_unsupported_test").with_label("Forced");
        unsupported_instance
            .options
            .insert("label".to_owned(), serde_json::json!("AlsoIgnored"));
        assert_eq!(
            resolve_widget_label(
                &unsupported,
                &unsupported_instance,
                &GlobalConfig::default()
            ),
            None
        );
        let mut spans = Vec::new();
        push_label_prefix(
            &unsupported,
            &mut spans,
            &unsupported_instance,
            &GlobalConfig::default(),
        );
        assert!(spans.is_empty());
    }

    #[test]
    fn resolve_widget_label_sanitizes_control_bytes_and_blank_inputs() {
        let widget = LabelCapableWidget;
        let globals = GlobalConfig::default();

        let ansi_instance =
            WidgetInstance::new("label_capable_test").with_label("\x1b[31mGPU\x07\n");
        assert_eq!(
            resolve_widget_label(&widget, &ansi_instance, &globals).as_deref(),
            Some("[31mGPU")
        );

        let padded_instance = WidgetInstance::new("label_capable_test").with_label("  mem  ");
        assert_eq!(
            resolve_widget_label(&widget, &padded_instance, &globals).as_deref(),
            Some("mem")
        );

        let mut blank_instance = WidgetInstance::new("label_capable_test").with_label(" \x1b\t\n ");
        blank_instance
            .options
            .insert("label".to_owned(), serde_json::json!("old"));
        assert_eq!(
            resolve_widget_label(&widget, &blank_instance, &globals),
            None
        );
    }
}
