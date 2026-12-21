//! Static layout, symbol, separator, flex spacer, and hyperlink widgets (`D1`–`D3`).

use crate::config::{GlobalConfig, HideCondition, WidgetInstance, widget_ids};
use crate::ingest::RenderContext;
use crate::widgets::catalog::{clean_non_empty, push_icon_prefix, sanitize_span_text};
use crate::widgets::contract::{
    OutputSpan, RenderEvalOptions, RenderedSegment, Severity, Widget, WidgetCapabilities,
    WidgetCategory, WidgetDescriptor, WidgetOutput, effective_raw,
};
use crate::widgets::format::sanitize_hyperlink_url;
use crate::widgets::hide::{HideSignals, should_hide};
use crate::widgets::options::{
    ICON_OPTION, OptionBag, OptionDefault, OptionDescriptor, OptionKind,
};
use crate::widgets::registry::WidgetRegistry;

pub(crate) fn register(registry: &mut WidgetRegistry) {
    registry
        .register(CustomTextWidget)
        .expect("custom_text ID must be unique");
    registry
        .register(CustomSymbolWidget)
        .expect("custom_symbol ID must be unique");
    registry
        .register(SeparatorWidget)
        .expect("separator ID must be unique");
    registry
        .register(FlexSpacerWidget)
        .expect("flex_spacer ID must be unique");
    registry
        .register(LinkWidget)
        .expect("link ID must be unique");
}

static CUSTOM_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::Empty,
    HideCondition::NoData,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static SEPARATOR_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::Empty,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static FLEX_SPACER_HIDE_CONDITIONS: &[HideCondition] =
    &[HideCondition::Idle, HideCondition::MergeTargetHidden];

// ---------------------------------------------------------------------------
// custom_text
// ---------------------------------------------------------------------------

static CUSTOM_TEXT_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "text",
        label: "Text",
        description: "Static UTF-8 text displayed by this widget.",
        kind: OptionKind::Text {
            placeholder: "Custom label",
            max_len: Some(120),
        },
        default: OptionDefault::Text(""),
    },
];

static CUSTOM_TEXT_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::CUSTOM_TEXT,
    display_name: "Custom Text",
    description: "Displays user-defined static text with an optional icon prefix.",
    category: WidgetCategory::LayoutComposition,
    keywords: &["custom", "text", "label", "static", "banner"],
    options: CUSTOM_TEXT_OPTIONS,
    supported_hide_conditions: CUSTOM_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        is_layout_element: true,
        ..WidgetCapabilities::NONE
    },
};

/// Static user-defined text widget (`D1`).
pub struct CustomTextWidget;

impl Widget for CustomTextWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &CUSTOM_TEXT_DESCRIPTOR
    }

    fn render(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let bag = OptionBag::from_instance(instance);
        let raw_mode = effective_raw(instance, globals);
        let visible = bag
            .get_optional_str("text")
            .map(sanitize_span_text)
            .filter(|text| !text.trim().is_empty());

        let mut signals = HideSignals::from_context(ctx);
        signals.is_empty = visible.is_none();
        signals.no_data = visible.is_none();

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(text) = visible else {
            return WidgetOutput::Hidden;
        };

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        spans.push(OutputSpan::normal(text));

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(Severity::Normal))
    }
}

// ---------------------------------------------------------------------------
// custom_symbol
// ---------------------------------------------------------------------------

static CUSTOM_SYMBOL_OPTIONS: &[OptionDescriptor] = &[OptionDescriptor {
    key: "symbol",
    label: "Symbol",
    description: "Static glyph or symbol rendered as an icon span.",
    kind: OptionKind::Glyph {
        presets: &["*", "|", "/", ">", "::", "->", "•", "◆"],
    },
    default: OptionDefault::Text("*"),
}];

static CUSTOM_SYMBOL_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::CUSTOM_SYMBOL,
    display_name: "Custom Symbol",
    description: "Displays a static user-chosen symbol or glyph.",
    category: WidgetCategory::LayoutComposition,
    keywords: &["custom", "symbol", "glyph", "icon", "badge"],
    options: CUSTOM_SYMBOL_OPTIONS,
    supported_hide_conditions: CUSTOM_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        is_layout_element: true,
        ..WidgetCapabilities::NONE
    },
};

/// Static symbol/glyph picker widget (`D1`).
pub struct CustomSymbolWidget;

impl Widget for CustomSymbolWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &CUSTOM_SYMBOL_DESCRIPTOR
    }

    fn render(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        _globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let bag = OptionBag::from_instance(instance);
        let symbol = clean_non_empty(Some(bag.get_str("symbol", "*")));

        let mut signals = HideSignals::from_context(ctx);
        signals.is_empty = symbol.is_none();
        signals.no_data = symbol.is_none();

        if should_hide(&instance.hide_when, signals, eval) {
            return WidgetOutput::Hidden;
        }
        let Some(glyph) = symbol else {
            return WidgetOutput::Hidden;
        };

        WidgetOutput::Visible(
            RenderedSegment::new(vec![OutputSpan::icon(glyph)]).with_severity(Severity::Normal),
        )
    }
}

// ---------------------------------------------------------------------------
// separator
// ---------------------------------------------------------------------------

static SEPARATOR_OPTIONS: &[OptionDescriptor] = &[OptionDescriptor {
    key: "text",
    label: "Separator Text",
    description: "Divider characters emitted between adjacent widgets.",
    kind: OptionKind::Text {
        placeholder: "|",
        max_len: Some(16),
    },
    default: OptionDefault::Text("|"),
}];

static SEPARATOR_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::SEPARATOR,
    display_name: "Separator",
    description: "Explicit visual divider between adjacent widgets on a status line.",
    category: WidgetCategory::LayoutComposition,
    keywords: &["separator", "divider", "pipe", "bar", "layout"],
    options: SEPARATOR_OPTIONS,
    supported_hide_conditions: SEPARATOR_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        is_layout_element: true,
        ..WidgetCapabilities::NONE
    },
};

/// Explicit layout separator widget (`D2`).
pub struct SeparatorWidget;

impl Widget for SeparatorWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &SEPARATOR_DESCRIPTOR
    }

    fn render(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        _globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let bag = OptionBag::from_instance(instance);
        let sanitized = sanitize_span_text(bag.get_str("text", "|"));
        let is_empty = sanitized.trim().is_empty();

        let mut signals = HideSignals::from_context(ctx);
        signals.is_empty = is_empty;

        if should_hide(&instance.hide_when, signals, eval) || is_empty {
            return WidgetOutput::Hidden;
        }

        WidgetOutput::Visible(RenderedSegment::separator(vec![OutputSpan::muted(
            sanitized,
        )]))
    }
}

// ---------------------------------------------------------------------------
// flex_spacer
// ---------------------------------------------------------------------------

static FLEX_SPACER_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::FLEX_SPACER,
    display_name: "Flex Spacer",
    description: "Expanding spacer that pushes subsequent widgets to the right.",
    category: WidgetCategory::LayoutComposition,
    keywords: &["flex", "spacer", "align", "right", "gap", "layout"],
    options: &[],
    supported_hide_conditions: FLEX_SPACER_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        is_layout_element: true,
        ..WidgetCapabilities::NONE
    },
};

/// Expanding horizontal flex-spacer primitive (`D2`).
pub struct FlexSpacerWidget;

impl Widget for FlexSpacerWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &FLEX_SPACER_DESCRIPTOR
    }

    fn render(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        _globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let signals = HideSignals::from_context(ctx);
        if should_hide(&instance.hide_when, signals, eval) {
            return WidgetOutput::Hidden;
        }

        WidgetOutput::FlexSpacer
    }
}

// ---------------------------------------------------------------------------
// link
// ---------------------------------------------------------------------------

static LINK_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "url",
        label: "Target URL",
        description: "Destination URL attached as an OSC 8 hyperlink in statusLine mode.",
        kind: OptionKind::Text {
            placeholder: "https://example.com",
            max_len: Some(512),
        },
        default: OptionDefault::Text(""),
    },
    OptionDescriptor {
        key: "label",
        label: "Visible Label",
        description: "Text shown for the link (falls back to host/path when omitted).",
        kind: OptionKind::Text {
            placeholder: "Docs",
            max_len: Some(80),
        },
        default: OptionDefault::Text(""),
    },
];

static LINK_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::LINK,
    display_name: "Hyperlink",
    description: "Displays a clickable OSC 8 hyperlink that degrades cleanly in plain-text mode.",
    category: WidgetCategory::LayoutComposition,
    keywords: &["link", "url", "hyperlink", "osc8", "web"],
    options: LINK_OPTIONS,
    supported_hide_conditions: CUSTOM_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_hyperlink: true,
        is_layout_element: true,
        ..WidgetCapabilities::NONE
    },
};

/// Clickable OSC 8 hyperlink widget with plain-text fallback (`D3`).
pub struct LinkWidget;

impl Widget for LinkWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &LINK_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f0c1}")
    }

    fn render(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let bag = OptionBag::from_instance(instance);
        let raw_mode = effective_raw(instance, globals);
        let sanitized_url = bag
            .get_optional_str("url")
            .and_then(|raw| sanitize_hyperlink_url(raw, false));
        let sanitized_label = clean_non_empty(bag.get_optional_str("label"));

        let visible_text = sanitized_label.or_else(|| {
            sanitized_url
                .as_deref()
                .map(extract_url_host_or_path)
                .filter(|s| !s.trim().is_empty())
        });

        let mut signals = HideSignals::from_context(ctx);
        signals.is_empty = visible_text.is_none();
        signals.no_data = visible_text.is_none();

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(visible) = visible_text else {
            return WidgetOutput::Hidden;
        };

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);

        let mut value_span = OutputSpan::value(visible);
        if let Some(url) = sanitized_url {
            value_span = value_span.with_hyperlink(&url);
        }
        spans.push(value_span);

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(Severity::Normal))
    }
}

fn extract_url_host_or_path(url: &str) -> String {
    if let Some(idx) = url.find("://") {
        let rest = &url[idx + 3..];
        let trimmed = if rest.starts_with('/') {
            rest
        } else {
            rest.trim_end_matches('/')
        };
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    url.to_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::widgets::SpanRole;

    #[test]
    fn custom_text_symbol_separator_and_flex_spacer_render_expected_outputs() {
        let ctx = RenderContext::default();
        let globals = GlobalConfig::default();

        let mut text_inst = WidgetInstance::new(widget_ids::CUSTOM_TEXT);
        assert!(
            CustomTextWidget
                .render(&ctx, &text_inst, &globals, RenderEvalOptions::default())
                .is_hidden()
        );
        text_inst
            .options
            .insert("text".to_owned(), json!("env: prod\x1b[31m\x07"));
        text_inst.options.insert("icon".to_owned(), json!("◆"));
        let text_out =
            CustomTextWidget.render(&ctx, &text_inst, &globals, RenderEvalOptions::default());
        assert_eq!(text_out.plain_text(), "◆ env: prod[31m");

        let mut sym_inst = WidgetInstance::new(widget_ids::CUSTOM_SYMBOL);
        let sym_out =
            CustomSymbolWidget.render(&ctx, &sym_inst, &globals, RenderEvalOptions::default());
        assert_eq!(sym_out.plain_text(), "*");
        assert_eq!(sym_out.as_segment().unwrap().spans[0].role, SpanRole::Icon);
        sym_inst.options.insert("symbol".to_owned(), json!("   "));
        assert!(
            CustomSymbolWidget
                .render(&ctx, &sym_inst, &globals, RenderEvalOptions::default())
                .is_hidden()
        );

        let mut sep_inst = WidgetInstance::new(widget_ids::SEPARATOR);
        let sep_out =
            SeparatorWidget.render(&ctx, &sep_inst, &globals, RenderEvalOptions::default());
        let sep_seg = sep_out.as_segment().unwrap();
        assert!(sep_seg.is_separator);
        assert_eq!(sep_seg.plain_text(), "|");
        sep_inst
            .options
            .insert("text".to_owned(), json!(" :: \x1b[0m"));
        assert_eq!(
            SeparatorWidget
                .render(&ctx, &sep_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            " :: [0m"
        );

        let spacer_inst = WidgetInstance::new(widget_ids::FLEX_SPACER);
        assert!(
            FlexSpacerWidget
                .render(&ctx, &spacer_inst, &globals, RenderEvalOptions::default())
                .is_flex_spacer()
        );
        assert!(
            FlexSpacerWidget
                .render(
                    &ctx,
                    &spacer_inst,
                    &globals,
                    RenderEvalOptions::default().with_merge_target_hidden(false),
                )
                .is_flex_spacer()
        );
        let spacer_merge = WidgetInstance::new(widget_ids::FLEX_SPACER)
            .with_hide_when(vec![HideCondition::MergeTargetHidden]);
        assert!(
            FlexSpacerWidget
                .render(
                    &ctx,
                    &spacer_merge,
                    &globals,
                    RenderEvalOptions::default().with_merge_target_hidden(true),
                )
                .is_hidden()
        );
    }

    #[test]
    fn link_widget_sanitizes_urls_and_falls_back_to_host_path() {
        let ctx = RenderContext::default();
        let globals = GlobalConfig::default();

        let empty_link = WidgetInstance::new(widget_ids::LINK);
        assert!(
            LinkWidget
                .render(&ctx, &empty_link, &globals, RenderEvalOptions::default())
                .is_hidden()
        );

        let mut host_fallback = WidgetInstance::new(widget_ids::LINK);
        host_fallback.options.insert(
            "url".to_owned(),
            json!("https://github.com/shyguy/agy-statusline\x07\n"),
        );
        let fallback_out =
            LinkWidget.render(&ctx, &host_fallback, &globals, RenderEvalOptions::default());
        assert_eq!(
            fallback_out.plain_text(),
            "github.com/shyguy/agy-statusline"
        );
        assert_eq!(
            fallback_out.as_segment().unwrap().spans[0]
                .hyperlink
                .as_deref(),
            Some("https://github.com/shyguy/agy-statusline")
        );

        let mut labeled = host_fallback;
        labeled.options.insert("label".to_owned(), json!("Repo"));
        labeled.options.insert("icon".to_owned(), json!("🔗"));
        let labeled_out = LinkWidget.render(&ctx, &labeled, &globals, RenderEvalOptions::default());
        assert_eq!(labeled_out.plain_text(), "🔗 Repo");
        assert_eq!(
            labeled_out.as_segment().unwrap().spans[2]
                .hyperlink
                .as_deref(),
            Some("https://github.com/shyguy/agy-statusline")
        );
    }

    #[test]
    fn layout_widgets_keep_supports_label_false_and_link_preserves_options_label_in_raw_mode() {
        let ctx = RenderContext::default();
        let globals = GlobalConfig::default();

        for widget in [
            &CustomTextWidget as &dyn Widget,
            &CustomSymbolWidget as &dyn Widget,
            &SeparatorWidget as &dyn Widget,
            &FlexSpacerWidget as &dyn Widget,
            &LinkWidget as &dyn Widget,
        ] {
            assert!(!widget.descriptor().capabilities.supports_label);
        }

        let mut custom_text = WidgetInstance::new(widget_ids::CUSTOM_TEXT).with_label("IGNORED");
        custom_text
            .options
            .insert("text".to_owned(), json!("hello"));
        assert_eq!(
            CustomTextWidget
                .render(&ctx, &custom_text, &globals, RenderEvalOptions::default())
                .plain_text(),
            "hello"
        );

        let mut link = WidgetInstance::new(widget_ids::LINK).with_label("IGNORED");
        link.options
            .insert("url".to_owned(), json!("https://example.com"));
        link.options.insert("label".to_owned(), json!("Docs"));
        link.raw = Some(true);
        let out = LinkWidget.render(&ctx, &link, &globals, RenderEvalOptions::default());
        assert_eq!(out.plain_text(), "Docs");
        assert_eq!(out.as_segment().unwrap().spans[0].role, SpanRole::Value);
    }
}
