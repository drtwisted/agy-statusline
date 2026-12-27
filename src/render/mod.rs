//! Multi-line ANSI layout engine, terminal width truncation, `--title` plain text, and hit spans (Wave 6).

pub mod caps;
pub mod color;
pub mod layout;
pub mod nerd_font;
pub mod pipeline;
pub mod style;
pub mod title;
pub mod width;

use std::fmt;

use crate::config::Config;
use crate::ingest::RenderContext;
use crate::widgets::WidgetRegistry;

pub use caps::{
    CapSide, ResolvedCap, contains_solid_cap_glyph, cutout_fg_for_globals,
    degrade_cap_for_nerd_font_off, degrade_separator_for_nerd_font_off, is_inward_cutout_cap,
    is_solid_cap_glyph, mirror_cap_str, resolve_cap_fg, resolve_cap_for_slot,
    resolve_cap_for_slot_on_side, resolve_cap_style, resolve_cap_style_for_fg,
    resolve_cap_style_for_symbol, resolve_cap_symbol, resolve_chained_boundary, sanitize_symbol,
    thin_divider_for_solid_cap,
};
pub use color::{
    ANSI_RESET, ColorEnv, OSC8_CLOSE, ResolvedColorLevel, ansi256_to_rgb, detect_color_level,
    downsample_color, format_styled_text, resolve_color_level, rgb_to_ansi256, rgb_to_basic16,
    write_osc8_open, write_sgr_open,
};
pub use layout::{render_status_line, render_status_line_with_hooks};
pub use nerd_font::{
    NERD_FONT_ENV_KEY, default_os_font_dirs, detect_nerd_font_cached, detect_nerd_font_in_dirs,
    is_nerd_font_filename, parse_nerd_font_env,
};
pub use pipeline::{
    NoopPostProcessor, RenderOptions, RenderPostProcessor, RenderedLine, RenderedStatusLine,
    ResolvedSeparator, SeparatorRenderer, SeparatorSlotContext, StandardSeparatorRenderer,
    StyledRun, WidgetHitSpan,
};
pub use style::{
    DEFAULT_CAPSULE_SURFACE_ALT_BG, DEFAULT_CAPSULE_SURFACE_BG, EffectivePadding, InheritedColors,
    ResolvedStyle, SpanStyleContext, effective_merge_mode, is_capsule_mode_active, outer_bar_bg,
    resolve_element_bg, resolve_separator_style, resolve_separator_style_for_capsule_mode,
    resolve_slot_padding, resolve_span_style, resolve_span_style_with_context,
    resolve_widget_base_style, resolve_widget_base_style_with_context, suppresses_separator,
};
pub use title::{
    DEFAULT_TITLE_SEPARATOR, RenderedTitle, render_title, sanitize_title_separator,
    sanitize_title_text,
};
pub use width::{
    TruncateResult, display_width, display_width_plain, grapheme_width, strip_ansi,
    truncate_to_width,
};

/// Unified Wave 6 rendering facade encapsulating a [`WidgetRegistry`] and injectable v2 layout
/// hooks for CLI (`statusLine` / `--title`) and TUI workbench callers.
pub struct RenderEngine {
    registry: WidgetRegistry,
    separator_renderer: Box<dyn SeparatorRenderer>,
    post_processor: Box<dyn RenderPostProcessor>,
}

impl Default for RenderEngine {
    fn default() -> Self {
        Self::with_builtins()
    }
}

impl fmt::Debug for RenderEngine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RenderEngine")
            .field("registry", &self.registry)
            .finish_non_exhaustive()
    }
}

impl RenderEngine {
    /// Creates a [`RenderEngine`] pre-populated with all built-in widgets and standard v1 hooks.
    #[must_use]
    pub fn with_builtins() -> Self {
        Self::new(WidgetRegistry::with_builtins())
    }

    /// Creates a [`RenderEngine`] wrapping `registry` with [`StandardSeparatorRenderer`] and
    /// [`NoopPostProcessor`].
    #[must_use]
    pub fn new(registry: WidgetRegistry) -> Self {
        Self {
            registry,
            separator_renderer: Box::new(StandardSeparatorRenderer),
            post_processor: Box::new(NoopPostProcessor),
        }
    }

    /// Replaces the [`SeparatorRenderer`] hook used between adjacent non-merged content widgets.
    #[must_use]
    pub fn with_separator_renderer<S: SeparatorRenderer + 'static>(mut self, renderer: S) -> Self {
        self.separator_renderer = Box::new(renderer);
        self
    }

    /// Replaces the [`RenderPostProcessor`] hook invoked after layout and before ANSI emission.
    #[must_use]
    pub fn with_post_processor<P: RenderPostProcessor + 'static>(mut self, processor: P) -> Self {
        self.post_processor = Box::new(processor);
        self
    }

    /// Returns a shared reference to the engine's [`WidgetRegistry`].
    #[must_use]
    pub const fn registry(&self) -> &WidgetRegistry {
        &self.registry
    }

    /// Returns a mutable reference to the engine's [`WidgetRegistry`] for registering custom widgets.
    pub fn registry_mut(&mut self) -> &mut WidgetRegistry {
        &mut self.registry
    }

    /// Renders all configured status bar lines through the engine's registry and hooks.
    #[must_use]
    pub fn render_status_line(
        &self,
        config: &Config,
        ctx: &RenderContext,
        options: &RenderOptions,
    ) -> RenderedStatusLine {
        render_status_line_with_hooks(
            config,
            ctx,
            &self.registry,
            options,
            self.separator_renderer.as_ref(),
            self.post_processor.as_ref(),
        )
    }

    /// Renders `config.title` into clean single-line plain text through the engine's registry.
    #[must_use]
    pub fn render_title(
        &self,
        config: &Config,
        ctx: &RenderContext,
        options: &RenderOptions,
    ) -> RenderedTitle {
        render_title(config, ctx, &self.registry, options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        BasicColor, ColorSpec, GlobalConfig, LineConfig, TitleConfig, WidgetInstance, widget_ids,
    };
    use crate::ingest::{PayloadDecodeStatus, StdinPayload};
    use crate::widgets::{
        MockScenario, OutputSpan, RenderEvalOptions, RenderedSegment, Widget, WidgetCapabilities,
        WidgetCategory, WidgetDescriptor, WidgetOutput,
    };

    fn assert_send_sync<T: Send + Sync>() {}

    struct CustomBadgeWidget;

    static CUSTOM_BADGE_DESC: WidgetDescriptor = WidgetDescriptor {
        id: "test_custom_badge",
        display_name: "Custom Badge",
        description: "Test custom widget registered on RenderEngine.",
        category: WidgetCategory::LayoutComposition,
        keywords: &[],
        options: &[],
        supported_hide_conditions: &[],
        capabilities: WidgetCapabilities::NONE,
    };

    impl Widget for CustomBadgeWidget {
        fn descriptor(&self) -> &'static WidgetDescriptor {
            &CUSTOM_BADGE_DESC
        }

        fn render(
            &self,
            _ctx: &RenderContext,
            _instance: &WidgetInstance,
            _globals: &GlobalConfig,
            _eval: RenderEvalOptions,
        ) -> WidgetOutput {
            WidgetOutput::Visible(RenderedSegment::new(vec![
                OutputSpan::value("CUSTOM").with_fg(ColorSpec::Basic(BasicColor::Yellow)),
            ]))
        }
    }

    struct ArrowSeparator;

    impl SeparatorRenderer for ArrowSeparator {
        fn render_separator(&self, _ctx: &SeparatorSlotContext<'_>) -> Option<ResolvedSeparator> {
            Some(ResolvedSeparator::new(" >> ", ResolvedStyle::NONE))
        }
    }

    struct SuffixPostProcessor;

    impl RenderPostProcessor for SuffixPostProcessor {
        fn process(&self, _config: &Config, lines: &mut [RenderedLine]) {
            if let Some(first) = lines.first_mut() {
                first.styled_runs.push(StyledRun::from_style(
                    " [POST]",
                    ResolvedStyle::NONE,
                    None,
                    None,
                ));
            }
        }
    }

    #[test]
    fn render_engine_is_send_sync_and_implements_debug_and_default() {
        assert_send_sync::<RenderEngine>();

        let engine = RenderEngine::default();
        let debug_str = format!("{engine:?}");
        assert!(debug_str.contains("RenderEngine"));
        assert!(!engine.registry().is_empty());

        let ctx = MockScenario::Working.build_context();
        let cfg = Config::default();
        let opts = RenderOptions::default().with_home_dir("/Users/dev");

        let status = engine.render_status_line(&cfg, &ctx, &opts);
        assert_eq!(status.lines.len(), 1);
        assert!(status.lines[0].plain.contains("WORKING"));

        let title = engine.render_title(&cfg, &ctx, &opts);
        assert!(title.text.contains("WORKING"));
        assert!(!title.text.contains('\x1b'));
    }

    #[test]
    fn render_engine_supports_custom_widgets_and_v2_hooks() {
        let mut engine = RenderEngine::new(WidgetRegistry::new())
            .with_separator_renderer(ArrowSeparator)
            .with_post_processor(SuffixPostProcessor);

        engine
            .registry_mut()
            .register(CustomBadgeWidget)
            .expect("register custom badge");
        assert!(engine.registry().get("test_custom_badge").is_some());

        let cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![
                    WidgetInstance::new("test_custom_badge"),
                    WidgetInstance::new("test_custom_badge"),
                ],
                ..LineConfig::default()
            }],
            title: TitleConfig {
                widgets: vec![
                    WidgetInstance::new("test_custom_badge"),
                    WidgetInstance::new("test_custom_badge"),
                ],
                separator: Some(" / ".to_owned()),
                max_length: None,
                ..TitleConfig::default()
            },
            globals: GlobalConfig {
                default_padding: crate::config::PaddingSpec::uniform(0),
                ..GlobalConfig::default()
            },
            ..Config::default()
        };

        let ctx = RenderContext::new(
            StdinPayload::default(),
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );
        let opts = RenderOptions::default();

        let status = engine.render_status_line(&cfg, &ctx, &opts);
        assert_eq!(status.to_plain_string(), "CUSTOM >> CUSTOM [POST]");

        let title = engine.render_title(&cfg, &ctx, &opts);
        assert_eq!(title.text, "CUSTOM / CUSTOM");
        assert_eq!(title.display_width, 15);
        assert!(!title.truncated);

        // Built-in widget IDs are absent in empty registry until registered
        let missing_cfg = Config {
            title: TitleConfig {
                widgets: vec![WidgetInstance::new(widget_ids::AGENT_STATE)],
                ..TitleConfig::default()
            },
            ..Config::default()
        };
        assert_eq!(engine.render_title(&missing_cfg, &ctx, &opts).text, "");
    }
}
