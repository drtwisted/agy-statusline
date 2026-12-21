//! Single-line plain-text terminal window title renderer (`--title`, `E10`).

use crate::config::{Config, widget_ids};
use crate::ingest::RenderContext;
use crate::render::pipeline::RenderOptions;
use crate::render::width::{display_width_plain, strip_ansi, truncate_to_width};
use crate::widgets::{RenderEvalOptions, WidgetOutput, WidgetRegistry};

/// Default plain-text delimiter placed between non-empty title widgets when
/// `config.title.separator` is `None`.
pub const DEFAULT_TITLE_SEPARATOR: &str = " - ";

/// Rendered single-line plain-text window title result for `--title` and TUI previews.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenderedTitle {
    /// Clean single-line plain text with zero ANSI/OSC escapes or control characters.
    pub text: String,
    /// Measured terminal display width of [`Self::text`] in cells.
    pub display_width: usize,
    /// `true` when [`Self::text`] was truncated to fit `config.title.max_length`.
    pub truncated: bool,
}

/// Sanitizes widget output into single-line plain text suitable for terminal window titles.
///
/// - Strips ANSI CSI, OSC, DCS, APC, PM, SOS, and ESC sequences via [`strip_ansi`].
/// - Converts `\r`, `\n`, and `\t` to ASCII spaces.
/// - Drops all remaining Unicode control characters (`char::is_control`).
/// - Collapses consecutive whitespace runs into a single ASCII `' '` and trims leading/trailing
///   whitespace.
#[must_use]
pub fn sanitize_title_text(input: &str) -> String {
    let stripped = strip_ansi(input);
    let mut out = String::with_capacity(stripped.len());
    let mut prev_space = true;

    for ch in stripped.chars() {
        let mapped = match ch {
            '\r' | '\n' | '\t' => ' ',
            c if c.is_control() => continue,
            c if c.is_whitespace() => ' ',
            c => c,
        };

        if mapped == ' ' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(mapped);
            prev_space = false;
        }
    }

    if out.ends_with(' ') {
        out.pop();
    }

    out
}

/// Sanitizes a configured `title.separator` string while preserving intentional surrounding spaces.
///
/// Strips ANSI/OSC/DCS/ESC sequences via [`strip_ansi`], converts `\r`, `\n`, and `\t` to ASCII
/// spaces, and drops any remaining Unicode control characters (`char::is_control`).
#[must_use]
pub fn sanitize_title_separator(input: &str) -> String {
    let stripped = strip_ansi(input);
    let mut out = String::with_capacity(stripped.len());

    for ch in stripped.chars() {
        match ch {
            '\r' | '\n' | '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }

    out
}

/// Evaluates `config.title` into clean single-line plain text with optional `max_length` truncation.
#[must_use]
pub fn render_title(
    config: &Config,
    ctx: &RenderContext,
    registry: &WidgetRegistry,
    options: &RenderOptions,
) -> RenderedTitle {
    let mut parts: Vec<String> = Vec::with_capacity(config.title.widgets.len());
    let mut prev_hidden = false;

    for instance in &config.title.widgets {
        let eval = RenderEvalOptions {
            merge_target_hidden: prev_hidden,
            home_dir: options.home_dir.clone(),
            nerd_font: false,
        };
        let output = registry.render_widget(ctx, instance, &config.globals, eval);

        match output {
            WidgetOutput::Hidden => {
                if instance.widget_type != widget_ids::SEPARATOR
                    && instance.widget_type != widget_ids::FLEX_SPACER
                {
                    prev_hidden = true;
                }
            }
            WidgetOutput::FlexSpacer => {}
            WidgetOutput::Visible(segment) => {
                if segment.is_separator {
                    continue;
                }

                let raw_len: usize = segment.spans.iter().map(|span| span.text.len()).sum();
                let mut raw = String::with_capacity(raw_len);
                for span in &segment.spans {
                    raw.push_str(&span.text);
                }

                let cleaned = sanitize_title_text(&raw);
                if cleaned.is_empty() {
                    prev_hidden = true;
                } else {
                    prev_hidden = false;
                    parts.push(cleaned);
                }
            }
        }
    }

    if parts.is_empty() {
        return RenderedTitle::default();
    }

    let raw_separator = config
        .title
        .separator
        .as_deref()
        .unwrap_or(DEFAULT_TITLE_SEPARATOR);
    let separator = sanitize_title_separator(raw_separator);
    let joined = parts.join(&separator);

    if let Some(max_len) = config.title.max_length {
        let truncated = truncate_to_width(&joined, max_len);
        RenderedTitle {
            text: truncated.text,
            display_width: truncated.width,
            truncated: truncated.truncated,
        }
    } else {
        RenderedTitle {
            display_width: display_width_plain(&joined),
            text: joined,
            truncated: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::config::{
        BasicColor, ColorSpec, GlobalConfig, HideCondition, TitleConfig, WidgetInstance,
    };
    use crate::ingest::{PayloadDecodeStatus, StdinPayload};
    use crate::widgets::{
        OutputSpan, RenderedSegment, Widget, WidgetCapabilities, WidgetCategory, WidgetDescriptor,
        WidgetRegistry,
    };

    struct RawSequenceTestWidget;

    static RAW_SEQ_DESC: WidgetDescriptor = WidgetDescriptor {
        id: "test_raw_seq",
        display_name: "Test Raw Sequence",
        description: "Emits ANSI, OSC, newlines, tabs, control chars, and hyperlinks.",
        category: WidgetCategory::LayoutComposition,
        keywords: &[],
        options: &[],
        supported_hide_conditions: &[],
        capabilities: WidgetCapabilities::NONE,
    };

    impl Widget for RawSequenceTestWidget {
        fn descriptor(&self) -> &'static WidgetDescriptor {
            &RAW_SEQ_DESC
        }

        fn render(
            &self,
            _ctx: &RenderContext,
            instance: &WidgetInstance,
            _globals: &GlobalConfig,
            eval: RenderEvalOptions,
        ) -> WidgetOutput {
            if instance
                .hide_when
                .contains(&HideCondition::MergeTargetHidden)
                && eval.merge_target_hidden
            {
                return WidgetOutput::Hidden;
            }
            let text = instance
                .options
                .get("raw_text")
                .and_then(|v| v.as_str())
                .unwrap_or("default");
            let mut span = OutputSpan::value(text)
                .with_fg(ColorSpec::Basic(BasicColor::BrightCyan))
                .with_bold(true);
            if let Some(url) = instance.options.get("url").and_then(|v| v.as_str()) {
                span = span.with_hyperlink(url);
            }
            WidgetOutput::Visible(RenderedSegment::new(vec![span]))
        }
    }

    fn custom_text(text: &str) -> WidgetInstance {
        let mut inst = WidgetInstance::new(widget_ids::CUSTOM_TEXT);
        inst.options.insert("text".to_owned(), json!(text));
        inst
    }

    fn link_widget(url: &str, label: &str) -> WidgetInstance {
        let mut inst = WidgetInstance::new(widget_ids::LINK);
        inst.options.insert("url".to_owned(), json!(url));
        inst.options.insert("label".to_owned(), json!(label));
        inst
    }

    fn raw_seq_widget(raw_text: &str, url: Option<&str>) -> WidgetInstance {
        let mut inst = WidgetInstance::new("test_raw_seq");
        inst.options.insert("raw_text".to_owned(), json!(raw_text));
        if let Some(u) = url {
            inst.options.insert("url".to_owned(), json!(u));
        }
        inst
    }

    #[test]
    fn sanitize_title_text_strips_escapes_controls_and_normalizes_whitespace() {
        let dirty = " \t\n\x1b[38;2;255;0;0mHello\x1b[0m\x07\u{000b}\r\n  \x1b]8;;https://example.com\x1b\\World\x1b]8;;\x1b\\ \u{0085} \x1bP1$q\x1b\\!\n ";
        assert_eq!(sanitize_title_text(dirty), "Hello World !");

        assert_eq!(sanitize_title_text("   \r\n\t\x07\u{007f}  "), "");
        assert_eq!(
            sanitize_title_text("  single   line \t text  "),
            "single line text"
        );
    }

    #[test]
    fn sanitize_title_separator_strips_escapes_and_controls_while_preserving_spaces() {
        assert_eq!(sanitize_title_separator(" - "), " - ");
        assert_eq!(sanitize_title_separator(""), "");
        assert_eq!(sanitize_title_separator("\x1b[33m | \x1b[0m\x07"), " | ");
        assert_eq!(sanitize_title_separator("\t::\n"), " :: ");
    }

    #[test]
    fn render_title_drops_hyperlinks_styles_hidden_flex_and_separators() {
        let mut registry = WidgetRegistry::with_builtins();
        registry
            .register(RawSequenceTestWidget)
            .expect("register raw test widget");

        let ctx = RenderContext::new(
            StdinPayload {
                agent_state: Some("WORKING".to_owned()),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );

        let config = Config {
            title: TitleConfig {
                widgets: vec![
                    link_widget("https://github.com/org/repo", "Repo"),
                    WidgetInstance::new(widget_ids::SEPARATOR),
                    WidgetInstance::new(widget_ids::GIT_STATUS)
                        .with_hide_when(vec![HideCondition::NoVcs]),
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    raw_seq_widget(
                        "\x1b[31mBuild\x1b[0m\n\tStep\x07 2",
                        Some("https://ci.example.com/run/42"),
                    ),
                    WidgetInstance::new(widget_ids::SEPARATOR),
                    custom_text("Done"),
                ],
                separator: None,
                max_length: None,
                ..TitleConfig::default()
            },
            ..Config::default()
        };

        let rendered = render_title(&config, &ctx, &registry, &RenderOptions::default());
        assert_eq!(
            rendered,
            RenderedTitle {
                text: "Repo - Build Step 2 - Done".to_owned(),
                display_width: 26,
                truncated: false,
            }
        );
        assert!(!rendered.text.contains("https://"));
        assert!(!rendered.text.contains('\x1b'));
        assert!(!rendered.text.contains('|'));
    }

    #[test]
    fn render_title_propagates_merge_target_hidden_across_content_and_layout_widgets() {
        let mut registry = WidgetRegistry::with_builtins();
        registry
            .register(RawSequenceTestWidget)
            .expect("register raw test widget");

        let ctx = RenderContext::new(
            StdinPayload::default(),
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );

        let config = Config {
            title: TitleConfig {
                widgets: vec![
                    custom_text("Lead"),
                    // Hidden because no VCS in payload
                    WidgetInstance::new(widget_ids::GIT_STATUS)
                        .with_hide_when(vec![HideCondition::NoVcs]),
                    // Explicit separator & flex_spacer must preserve prev_hidden = true
                    WidgetInstance::new(widget_ids::SEPARATOR),
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    // Should hide via MergeTargetHidden
                    raw_seq_widget("ShouldHide1", None)
                        .with_hide_when(vec![HideCondition::MergeTargetHidden]),
                    // Chained MergeTargetHidden should also hide
                    custom_text("ShouldHide2")
                        .with_hide_when(vec![HideCondition::MergeTargetHidden]),
                    // Widget that sanitizes to empty sets prev_hidden = true for next
                    raw_seq_widget("   \n\x07  ", None),
                    custom_text("ShouldHideAfterEmpty")
                        .with_hide_when(vec![HideCondition::MergeTargetHidden]),
                    // Visible widget resets prev_hidden = false
                    custom_text("Tail"),
                    custom_text("KeptAfterVisible")
                        .with_hide_when(vec![HideCondition::MergeTargetHidden]),
                ],
                separator: Some(" | ".to_owned()),
                max_length: None,
                ..TitleConfig::default()
            },
            ..Config::default()
        };

        let rendered = render_title(&config, &ctx, &registry, &RenderOptions::default());
        assert_eq!(rendered.text, "Lead | Tail | KeptAfterVisible");
        assert!(!rendered.truncated);
    }

    #[test]
    fn render_title_handles_all_hidden_empty_and_separator_variants() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::new(
            StdinPayload::default(),
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );

        let all_hidden = Config {
            title: TitleConfig {
                widgets: vec![
                    WidgetInstance::new(widget_ids::GIT_STATUS)
                        .with_hide_when(vec![HideCondition::NoVcs]),
                    WidgetInstance::new(widget_ids::SEPARATOR),
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    custom_text("   "),
                ],
                separator: Some(" - ".to_owned()),
                max_length: Some(80),
                ..TitleConfig::default()
            },
            ..Config::default()
        };
        assert_eq!(
            render_title(&all_hidden, &ctx, &registry, &RenderOptions::default()),
            RenderedTitle {
                text: String::new(),
                display_width: 0,
                truncated: false,
            }
        );

        let empty_sep = Config {
            title: TitleConfig {
                widgets: vec![custom_text("Alpha"), custom_text("Beta")],
                separator: Some(String::new()),
                max_length: None,
                ..TitleConfig::default()
            },
            ..Config::default()
        };
        assert_eq!(
            render_title(&empty_sep, &ctx, &registry, &RenderOptions::default()),
            RenderedTitle {
                text: "AlphaBeta".to_owned(),
                display_width: 9,
                truncated: false,
            }
        );

        let dirty_sep = Config {
            title: TitleConfig {
                widgets: vec![custom_text("One"), custom_text("Two")],
                separator: Some("\x1b[31m :: \x1b[0m\n\x07".to_owned()),
                max_length: None,
                ..TitleConfig::default()
            },
            ..Config::default()
        };
        assert_eq!(
            render_title(&dirty_sep, &ctx, &registry, &RenderOptions::default()),
            RenderedTitle {
                text: "One ::  Two".to_owned(),
                display_width: 11,
                truncated: false,
            }
        );
    }

    #[test]
    fn render_title_truncates_with_grapheme_and_cjk_zwj_safety() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::new(
            StdinPayload::default(),
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );

        let make_cfg = |text: &str, max_length: Option<usize>| Config {
            title: TitleConfig {
                widgets: vec![custom_text(text)],
                separator: Some(" - ".to_owned()),
                max_length,
                ..TitleConfig::default()
            },
            ..Config::default()
        };

        let exact = render_title(
            &make_cfg("hello", Some(5)),
            &ctx,
            &registry,
            &RenderOptions::default(),
        );
        assert_eq!(
            exact,
            RenderedTitle {
                text: "hello".to_owned(),
                display_width: 5,
                truncated: false,
            }
        );

        let ellipsized = render_title(
            &make_cfg("abcdefghij", Some(7)),
            &ctx,
            &registry,
            &RenderOptions::default(),
        );
        assert_eq!(
            ellipsized,
            RenderedTitle {
                text: "abcd...".to_owned(),
                display_width: 7,
                truncated: true,
            }
        );

        let cjk = render_title(
            &make_cfg("你好世界", Some(6)),
            &ctx,
            &registry,
            &RenderOptions::default(),
        );
        assert_eq!(
            cjk,
            RenderedTitle {
                text: "你...".to_owned(),
                display_width: 5,
                truncated: true,
            }
        );

        let zwj = render_title(
            &make_cfg("👨‍👩‍👧‍👦abcdef", Some(5)),
            &ctx,
            &registry,
            &RenderOptions::default(),
        );
        assert_eq!(
            zwj,
            RenderedTitle {
                text: "👨‍👩‍👧‍👦...".to_owned(),
                display_width: 5,
                truncated: true,
            }
        );

        let hard_clip_3 = render_title(
            &make_cfg("abcdef", Some(3)),
            &ctx,
            &registry,
            &RenderOptions::default(),
        );
        assert_eq!(
            hard_clip_3,
            RenderedTitle {
                text: "abc".to_owned(),
                display_width: 3,
                truncated: true,
            }
        );

        let zero_budget = render_title(
            &make_cfg("abcdef", Some(0)),
            &ctx,
            &registry,
            &RenderOptions::default(),
        );
        assert_eq!(
            zero_budget,
            RenderedTitle {
                text: String::new(),
                display_width: 0,
                truncated: true,
            }
        );
    }
}
