//! Model identity, context window occupancy, and context progress bar widgets (`A3`, `A4`, `A5`).

use crate::config::{GlobalConfig, HideCondition, WidgetInstance, widget_ids};
use crate::ingest::RenderContext;
use crate::widgets::catalog::{clean_non_empty, push_icon_prefix, push_label_prefix};
use crate::widgets::contract::{
    OutputSpan, RenderEvalOptions, RenderedSegment, Severity, Widget, WidgetCapabilities,
    WidgetCategory, WidgetDescriptor, WidgetOutput, effective_raw,
};
use crate::widgets::format::{effective_number_format, format_percent, format_u64};
use crate::widgets::hide::{HideSignals, should_hide};
use crate::widgets::options::{
    EnumVariant, ICON_OPTION, OptionBag, OptionDefault, OptionDescriptor, OptionKind,
};
use crate::widgets::registry::WidgetRegistry;

pub(crate) fn register(registry: &mut WidgetRegistry) {
    registry
        .register(ModelWidget)
        .expect("model ID must be unique");
    registry
        .register(ContextWindowWidget)
        .expect("context_window ID must be unique");
    registry
        .register(ContextBarWidget)
        .expect("context_bar ID must be unique");
}

static MODEL_CONTEXT_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static CONTEXT_METRIC_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::Zero,
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

// ---------------------------------------------------------------------------
// model
// ---------------------------------------------------------------------------

static MODEL_NAME_SOURCES: &[EnumVariant] = &[
    EnumVariant {
        value: "display_name",
        label: "Display Name",
        description: "Prefer model.display_name and fall back to model.id when blank.",
    },
    EnumVariant {
        value: "id",
        label: "Model ID",
        description: "Prefer canonical model.id and fall back to model.display_name when blank.",
    },
];

static MODEL_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "name_source",
        label: "Name Source",
        description: "Choose whether to display the human-readable model name or canonical ID.",
        kind: OptionKind::Enum {
            variants: MODEL_NAME_SOURCES,
        },
        default: OptionDefault::Text("display_name"),
    },
    OptionDescriptor {
        key: "show_effort",
        label: "Show Effort Tier",
        description: "Append reasoning effort tier in parentheses when provided by the payload.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
    OptionDescriptor {
        key: "short_effort",
        label: "Short Effort Tier",
        description: "Abbreviate effort tiers (e.g., high -> H, medium -> M, low -> L).",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(false),
    },
];

static MODEL_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::MODEL,
    display_name: "Model",
    description: "Displays the active LLM model name or ID and optional reasoning effort tier.",
    category: WidgetCategory::ModelContext,
    keywords: &[
        "model",
        "llm",
        "ai",
        "effort",
        "reasoning",
        "claude",
        "gemini",
    ],
    options: MODEL_OPTIONS,
    supported_hide_conditions: MODEL_CONTEXT_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_dim_parens: true,
        ..WidgetCapabilities::NONE
    },
};

/// Active LLM model identity and reasoning effort widget (`A3`).
pub struct ModelWidget;

impl Widget for ModelWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &MODEL_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f2db}")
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
        let name_source = bag.get_enum("name_source", &["display_name", "id"], "display_name");
        let show_effort = bag.get_bool("show_effort", true);
        let short_effort = bag.get_bool("short_effort", false);

        let model = ctx.payload.model.as_ref();
        let display_name = clean_non_empty(model.and_then(|m| m.display_name.as_deref()));
        let model_id = clean_non_empty(model.and_then(|m| m.id.as_deref()));

        let chosen_name = match name_source {
            "id" => model_id.or(display_name),
            _ => display_name.or(model_id),
        };

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = chosen_name.is_none();
        signals.is_empty = chosen_name.is_none();

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(name) = chosen_name else {
            return WidgetOutput::Hidden;
        };

        let effort_suffix = if show_effort
            && let Some(effort) = clean_non_empty(model.and_then(|m| m.effort.as_deref()))
            && !has_trailing_effort_suffix(&name, &effort)
        {
            Some(if short_effort {
                abbreviate_effort(&effort)
            } else {
                effort
            })
        } else {
            None
        };

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);
        spans.push(OutputSpan::value(name));

        if let Some(effort_text) = effort_suffix {
            spans.push(OutputSpan::normal(" "));
            spans.push(OutputSpan::paren("("));
            spans.push(OutputSpan::muted(effort_text));
            spans.push(OutputSpan::paren(")"));
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(Severity::Normal))
    }
}

fn has_trailing_effort_suffix(name: &str, effort: &str) -> bool {
    let trimmed_effort = effort.trim();
    if trimmed_effort.is_empty() {
        return false;
    }
    let Some(without_close) = name.trim().strip_suffix(')') else {
        return false;
    };
    let Some(open_idx) = without_close.rfind('(') else {
        return false;
    };
    let inner = without_close[open_idx + 1..].trim();
    if inner.is_empty() {
        return false;
    }
    if inner.eq_ignore_ascii_case(trimmed_effort) {
        return true;
    }
    matches!(
        (
            canonical_effort_abbr(inner),
            canonical_effort_abbr(trimmed_effort)
        ),
        (Some(inner_abbr), Some(effort_abbr)) if inner_abbr == effort_abbr
    )
}

fn canonical_effort_abbr(effort: &str) -> Option<&'static str> {
    match effort.trim().to_ascii_lowercase().as_str() {
        "low" | "l" => Some("L"),
        "medium" | "med" | "m" => Some("M"),
        "high" | "h" => Some("H"),
        "max" | "xhigh" => Some("MAX"),
        "minimal" | "min" => Some("MIN"),
        "none" | "off" => Some("OFF"),
        _ => None,
    }
}

fn abbreviate_effort(effort: &str) -> String {
    canonical_effort_abbr(effort)
        .map(str::to_owned)
        .unwrap_or_else(|| effort.to_owned())
}

// ---------------------------------------------------------------------------
// Shared context occupancy & severity helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct ContextOccupancy {
    used_pct: Option<f64>,
    rem_pct: Option<f64>,
    used_tokens: Option<u64>,
    capacity_tokens: Option<u64>,
}

fn resolve_context_occupancy(ctx: &RenderContext) -> Option<ContextOccupancy> {
    let cw = ctx.payload.context_window.as_ref()?;
    let used_tokens = if cw.total_input_tokens.is_some() || cw.total_output_tokens.is_some() {
        Some(
            cw.total_input_tokens
                .unwrap_or(0)
                .saturating_add(cw.total_output_tokens.unwrap_or(0)),
        )
    } else {
        None
    };
    let capacity_tokens = cw.context_window_size;

    let used_pct = cw
        .used_percentage
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, 100.0))
        .or_else(|| {
            cw.remaining_percentage
                .filter(|v| v.is_finite())
                .map(|v| (100.0 - v).clamp(0.0, 100.0))
        })
        .or_else(|| match (used_tokens, capacity_tokens) {
            (Some(used), Some(cap)) if cap > 0 => {
                Some(((used as f64 / cap as f64) * 100.0).clamp(0.0, 100.0))
            }
            _ => None,
        });

    let rem_pct = cw
        .remaining_percentage
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, 100.0))
        .or_else(|| used_pct.map(|used| (100.0 - used).clamp(0.0, 100.0)));

    Some(ContextOccupancy {
        used_pct,
        rem_pct,
        used_tokens,
        capacity_tokens,
    })
}

fn context_severity(
    used_pct: Option<f64>,
    exceeds_200k: Option<bool>,
    warn_pct: f64,
    crit_pct: f64,
) -> Severity {
    if let Some(pct) = used_pct {
        if pct >= crit_pct {
            return Severity::Critical;
        }
        if pct >= warn_pct || exceeds_200k == Some(true) {
            return Severity::Warning;
        }
    } else if exceeds_200k == Some(true) {
        return Severity::Warning;
    }
    Severity::Normal
}

// ---------------------------------------------------------------------------
// context_window
// ---------------------------------------------------------------------------

static CONTEXT_DISPLAY_MODES: &[EnumVariant] = &[
    EnumVariant {
        value: "percent",
        label: "Used Percentage",
        description: "Show percentage of context window currently used.",
    },
    EnumVariant {
        value: "remaining",
        label: "Remaining Percentage",
        description: "Show percentage of context window remaining.",
    },
    EnumVariant {
        value: "tokens",
        label: "Token Ratio",
        description: "Show used/capacity token ratio (e.g., 88.2k/200k).",
    },
    EnumVariant {
        value: "both",
        label: "Percent & Tokens",
        description: "Show used percentage alongside the used/capacity token ratio.",
    },
];

static CONTEXT_WINDOW_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "display",
        label: "Display Mode",
        description: "Choose whether to show used percent, remaining percent, tokens, or both.",
        kind: OptionKind::Enum {
            variants: CONTEXT_DISPLAY_MODES,
        },
        default: OptionDefault::Text("percent"),
    },
    OptionDescriptor {
        key: "warn_percent",
        label: "Warning Threshold (%)",
        description: "Context occupancy percentage at or above which severity becomes Warning.",
        kind: OptionKind::Int {
            min: 1,
            max: 100,
            step: 5,
        },
        default: OptionDefault::Int(70),
    },
    OptionDescriptor {
        key: "critical_percent",
        label: "Critical Threshold (%)",
        description: "Context occupancy percentage at or above which severity becomes Critical.",
        kind: OptionKind::Int {
            min: 1,
            max: 100,
            step: 5,
        },
        default: OptionDefault::Int(85),
    },
];

static CONTEXT_WINDOW_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::CONTEXT_WINDOW,
    display_name: "Context Window",
    description: "Displays context window utilization percentage and/or token capacity ratio.",
    category: WidgetCategory::ModelContext,
    keywords: &["context", "window", "tokens", "usage", "capacity", "limit"],
    options: CONTEXT_WINDOW_OPTIONS,
    supported_hide_conditions: CONTEXT_METRIC_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_dim_parens: true,
        supports_number_format: true,
        ..WidgetCapabilities::NONE
    },
};

/// Context window utilization widget (`A4`).
pub struct ContextWindowWidget;

impl Widget for ContextWindowWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &CONTEXT_WINDOW_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f200}")
    }

    fn default_label(&self, _instance: &WidgetInstance) -> &'static str {
        "ctx"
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
        let nf = effective_number_format(instance, globals);
        let display = bag.get_enum(
            "display",
            &["percent", "remaining", "tokens", "both"],
            "percent",
        );
        let warn_pct = bag.get_int("warn_percent", 1, 100, 70) as f64;
        let crit_pct = bag.get_int("critical_percent", 1, 100, 85) as f64;

        let occupancy = resolve_context_occupancy(ctx);
        let no_data = match (occupancy, display) {
            (None, _) => true,
            (Some(occ), "tokens") => occ.used_tokens.is_none(),
            (Some(occ), "remaining") => occ.rem_pct.is_none(),
            (Some(occ), _) => occ.used_pct.is_none(),
        };
        let is_zero = match (occupancy, display) {
            (Some(occ), "tokens") => occ.used_tokens == Some(0),
            (Some(occ), _) => occ.used_pct.is_some_and(|pct| pct == 0.0),
            (None, _) => false,
        };

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = no_data;
        signals.is_empty = no_data;
        signals.is_zero = is_zero;

        if should_hide(&instance.hide_when, signals, eval.clone()) || no_data {
            return WidgetOutput::Hidden;
        }
        let Some(occ) = occupancy else {
            return WidgetOutput::Hidden;
        };

        let severity = context_severity(
            occ.used_pct,
            ctx.payload.exceeds_200k_tokens,
            warn_pct,
            crit_pct,
        );

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);

        match display {
            "remaining" => {
                let rem = occ.rem_pct.unwrap_or(0.0);
                spans.push(OutputSpan::value(format_percent(rem, nf)));
                if !raw_mode {
                    spans.push(OutputSpan::label(" left"));
                }
            }
            "tokens" => {
                let used = occ.used_tokens.unwrap_or(0);
                let token_text = match occ.capacity_tokens {
                    Some(cap) if cap > 0 => {
                        format!("{}/{}", format_u64(used, nf), format_u64(cap, nf))
                    }
                    _ => format_u64(used, nf),
                };
                spans.push(OutputSpan::value(token_text));
            }
            "both" => {
                let used_pct = occ.used_pct.unwrap_or(0.0);
                spans.push(OutputSpan::value(format_percent(used_pct, nf)));
                if let Some(used) = occ.used_tokens {
                    let ratio = match occ.capacity_tokens {
                        Some(cap) if cap > 0 => {
                            format!("{}/{}", format_u64(used, nf), format_u64(cap, nf))
                        }
                        _ => format_u64(used, nf),
                    };
                    spans.push(OutputSpan::normal(" "));
                    spans.push(OutputSpan::paren("("));
                    spans.push(OutputSpan::muted(ratio));
                    spans.push(OutputSpan::paren(")"));
                }
            }
            _ => {
                let used_pct = occ.used_pct.unwrap_or(0.0);
                spans.push(OutputSpan::value(format_percent(used_pct, nf)));
            }
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(severity))
    }
}

// ---------------------------------------------------------------------------
// context_bar
// ---------------------------------------------------------------------------

static CONTEXT_BAR_STYLES: &[EnumVariant] = &[
    EnumVariant {
        value: "ascii",
        label: "ASCII",
        description: "Bracketed ASCII bar using '=' and spaces (e.g., [====      ]).",
    },
    EnumVariant {
        value: "blocks",
        label: "Unicode Blocks",
        description: "Filled and shaded Unicode block bar (e.g., ████░░░░░░).",
    },
    EnumVariant {
        value: "braille",
        label: "Braille",
        description: "Compact high-density braille bar (e.g., ⣿⣿⣀⣀⣀).",
    },
];

static CONTEXT_BAR_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "width",
        label: "Bar Width",
        description: "Number of progress cells inside the bar (4..=40).",
        kind: OptionKind::Int {
            min: 4,
            max: 40,
            step: 2,
        },
        default: OptionDefault::Int(10),
    },
    OptionDescriptor {
        key: "style",
        label: "Bar Style",
        description: "Visual glyph set used to render the progress bar.",
        kind: OptionKind::Enum {
            variants: CONTEXT_BAR_STYLES,
        },
        default: OptionDefault::Text("ascii"),
    },
    OptionDescriptor {
        key: "show_percent",
        label: "Show Percentage",
        description: "Display the numeric percentage next to the progress bar.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
    OptionDescriptor {
        key: "warn_percent",
        label: "Warning Threshold (%)",
        description: "Context occupancy percentage at or above which severity becomes Warning.",
        kind: OptionKind::Int {
            min: 1,
            max: 100,
            step: 5,
        },
        default: OptionDefault::Int(70),
    },
    OptionDescriptor {
        key: "critical_percent",
        label: "Critical Threshold (%)",
        description: "Context occupancy percentage at or above which severity becomes Critical.",
        kind: OptionKind::Int {
            min: 1,
            max: 100,
            step: 5,
        },
        default: OptionDefault::Int(85),
    },
];

static CONTEXT_BAR_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::CONTEXT_BAR,
    display_name: "Context Bar",
    description: "Displays a proportional progress bar for context window occupancy.",
    category: WidgetCategory::ModelContext,
    keywords: &["context", "bar", "progress", "meter", "gauge", "occupancy"],
    options: CONTEXT_BAR_OPTIONS,
    supported_hide_conditions: CONTEXT_METRIC_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_number_format: true,
        ..WidgetCapabilities::NONE
    },
};

/// Context window progress bar widget (`A5`).
pub struct ContextBarWidget;

impl Widget for ContextBarWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &CONTEXT_BAR_DESCRIPTOR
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
        let nf = effective_number_format(instance, globals);
        let width = usize::try_from(bag.get_int("width", 4, 40, 10)).unwrap_or(10);
        let style = bag.get_enum("style", &["ascii", "blocks", "braille"], "ascii");
        let show_percent = bag.get_bool("show_percent", true);
        let warn_pct = bag.get_int("warn_percent", 1, 100, 70) as f64;
        let crit_pct = bag.get_int("critical_percent", 1, 100, 85) as f64;

        let occupancy = resolve_context_occupancy(ctx);
        let used_pct_opt = occupancy.and_then(|occ| occ.used_pct);
        let no_data = used_pct_opt.is_none();
        let is_zero = used_pct_opt.is_some_and(|pct| pct == 0.0);

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = no_data;
        signals.is_empty = no_data;
        signals.is_zero = is_zero;

        if should_hide(&instance.hide_when, signals, eval.clone()) || no_data {
            return WidgetOutput::Hidden;
        }
        let Some(used_pct) = used_pct_opt else {
            return WidgetOutput::Hidden;
        };

        let severity = context_severity(
            Some(used_pct),
            ctx.payload.exceeds_200k_tokens,
            warn_pct,
            crit_pct,
        );
        let bar = render_bar(used_pct, width, style);

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);
        spans.push(OutputSpan::value(bar));

        if show_percent {
            spans.push(OutputSpan::normal(" "));
            spans.push(OutputSpan::label(format_percent(used_pct, nf)));
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(severity))
    }
}

fn render_bar(used_pct: f64, width: usize, style: &str) -> String {
    let ratio = if used_pct.is_finite() {
        (used_pct / 100.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let filled = ((ratio * width as f64).round() as usize).min(width);
    let empty = width.saturating_sub(filled);

    match style {
        "blocks" => format!("{}{}", "█".repeat(filled), "░".repeat(empty)),
        "braille" => format!("{}{}", "⣿".repeat(filled), "⣀".repeat(empty)),
        _ => format!("[{}{}]", "=".repeat(filled), " ".repeat(empty)),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::config::{NumberFormatConfig, NumberFormatMode};
    use crate::ingest::{ContextWindowPayload, ModelPayload, PayloadDecodeStatus, StdinPayload};
    use crate::widgets::SpanRole;
    use crate::widgets::mocks::MockScenario;

    #[test]
    fn model_widget_supports_display_name_id_fallback_effort_and_raw() {
        let ctx = MockScenario::Working.build_context();
        let globals = GlobalConfig::default();

        // Default: display_name + full effort
        let mut inst = WidgetInstance::new(widget_ids::MODEL);
        inst.options.insert("icon".to_owned(), json!("🤖"));
        let out = ModelWidget.render(&ctx, &inst, &globals, RenderEvalOptions::default());
        assert_eq!(out.plain_text(), "🤖 Gemini Neon (high)");
        let spans = &out.as_segment().unwrap().spans;
        assert_eq!(spans[0].role, SpanRole::Icon);
        assert!(
            spans
                .iter()
                .any(|s| s.role == SpanRole::Paren && s.text == "(")
        );
        assert!(
            spans
                .iter()
                .any(|s| s.role == SpanRole::Paren && s.text == ")")
        );

        // ID mode + short_effort + raw mode
        inst.options.insert("name_source".to_owned(), json!("id"));
        inst.options.insert("short_effort".to_owned(), json!(true));
        inst.raw = Some(true);
        let raw_out = ModelWidget.render(&ctx, &inst, &globals, RenderEvalOptions::default());
        assert_eq!(raw_out.plain_text(), "gemini-neon (H)");

        // Fallback when display_name is blank
        let blank_display_ctx = RenderContext::new(
            StdinPayload {
                model: Some(ModelPayload {
                    id: Some("gemini-2.5-pro".to_owned()),
                    display_name: Some("   ".to_owned()),
                    effort: Some("medium".to_owned()),
                    ..ModelPayload::default()
                }),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        let fallback_inst = WidgetInstance::new(widget_ids::MODEL);
        assert_eq!(
            ModelWidget
                .render(
                    &blank_display_ctx,
                    &fallback_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "gemini-2.5-pro (medium)"
        );

        // Missing model hides cleanly
        let empty = RenderContext::default();
        assert!(
            ModelWidget
                .render(
                    &empty,
                    &fallback_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );
    }

    #[test]
    fn context_window_and_bar_handle_derived_pct_thresholds_and_styles() {
        let globals = GlobalConfig::default();

        // Derived percentage from tokens/capacity with NaN guard and exceeds_200k escalation
        let derived_ctx = RenderContext::new(
            StdinPayload {
                context_window: Some(ContextWindowPayload {
                    total_input_tokens: Some(73_600),
                    total_output_tokens: Some(0),
                    context_window_size: Some(200_000),
                    used_percentage: Some(f64::NAN),
                    remaining_percentage: None,
                    current_usage: None,
                    ..ContextWindowPayload::default()
                }),
                exceeds_200k_tokens: Some(true),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );

        let mut win_inst = WidgetInstance::new(widget_ids::CONTEXT_WINDOW);
        win_inst.options.insert("display".to_owned(), json!("both"));
        let win_out = ContextWindowWidget.render(
            &derived_ctx,
            &win_inst,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(win_out.plain_text(), "ctx 36.8% (73.6k/200k)");
        assert_eq!(win_out.as_segment().unwrap().severity, Severity::Warning);

        // High context triggers Critical
        let high_ctx = MockScenario::HighContext.build_context();
        let high_out = ContextWindowWidget.render(
            &high_ctx,
            &WidgetInstance::new(widget_ids::CONTEXT_WINDOW),
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(high_out.as_segment().unwrap().severity, Severity::Critical);
        assert_eq!(high_out.plain_text(), "ctx 88.4%");

        // Bar styles at 40% and width=10
        let bar_ctx = RenderContext::new(
            StdinPayload {
                context_window: Some(ContextWindowPayload {
                    used_percentage: Some(40.0),
                    ..ContextWindowPayload::default()
                }),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        let mut bar_inst = WidgetInstance::new(widget_ids::CONTEXT_BAR);
        bar_inst.number_format = Some(NumberFormatConfig {
            mode: NumberFormatMode::Whole,
            decimals: None,
        });
        assert_eq!(
            ContextBarWidget
                .render(&bar_ctx, &bar_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "[====      ] 40%"
        );

        bar_inst.options.insert("style".to_owned(), json!("blocks"));
        assert_eq!(
            ContextBarWidget
                .render(&bar_ctx, &bar_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "████░░░░░░ 40%"
        );

        bar_inst
            .options
            .insert("style".to_owned(), json!("braille"));
        bar_inst
            .options
            .insert("show_percent".to_owned(), json!(false));
        assert_eq!(
            ContextBarWidget
                .render(&bar_ctx, &bar_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "⣿⣿⣿⣿⣀⣀⣀⣀⣀⣀"
        );
    }

    #[test]
    fn model_and_context_widgets_label_precedence_and_retired_option() {
        let globals = GlobalConfig::default();
        let working = MockScenario::Working.build_context();

        assert!(ModelWidget.descriptor().capabilities.supports_label);
        assert!(ContextWindowWidget.descriptor().capabilities.supports_label);
        assert!(ContextBarWidget.descriptor().capabilities.supports_label);
        assert!(
            !ContextWindowWidget
                .descriptor()
                .options
                .iter()
                .any(|o| o.key == "label")
        );

        let cw_inst = WidgetInstance::new(widget_ids::CONTEXT_WINDOW);
        assert_eq!(ContextWindowWidget.default_label(&cw_inst), "ctx");
        assert_eq!(
            ContextWindowWidget
                .render(&working, &cw_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "ctx 37%"
        );

        // Legacy options.label fallback when WidgetInstance.label is None.
        let mut legacy_cw = cw_inst.clone();
        legacy_cw.options.insert("label".to_owned(), json!("C"));
        assert_eq!(
            ContextWindowWidget
                .render(&working, &legacy_cw, &globals, RenderEvalOptions::default())
                .plain_text(),
            "C 37%"
        );

        // Explicit WidgetInstance.label = "" hides default and legacy options.label while keeping " left" on remaining.
        let mut rem_hidden = legacy_cw.with_label("");
        rem_hidden
            .options
            .insert("display".to_owned(), json!("remaining"));
        assert_eq!(
            ContextWindowWidget
                .render(
                    &working,
                    &rem_hidden,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "63% left"
        );

        // model and context_bar honor WidgetInstance.label.
        assert_eq!(
            ModelWidget
                .render(
                    &working,
                    &WidgetInstance::new(widget_ids::MODEL).with_label("mdl"),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "mdl Gemini Neon (high)"
        );
        assert_eq!(
            ContextBarWidget
                .render(
                    &working,
                    &WidgetInstance::new(widget_ids::CONTEXT_BAR).with_label("bar"),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "bar [====      ] 37%"
        );
    }

    #[test]
    fn model_widget_deduplicates_trailing_parenthesized_effort_suffixes() {
        let globals = GlobalConfig::default();

        assert!(has_trailing_effort_suffix("Gemini 4 Hydrogen (Low)", "low"));
        assert!(has_trailing_effort_suffix("Gemini Carbon (M)", "medium"));
        assert!(has_trailing_effort_suffix("Gemini Neon (Med)", "medium"));
        assert!(has_trailing_effort_suffix("Gemini 4 (xhigh)", "max"));
        assert!(has_trailing_effort_suffix("Gemini 4 (MIN)", "minimal"));
        assert!(has_trailing_effort_suffix("Gemini 4 (off)", "none"));
        assert!(has_trailing_effort_suffix("Custom (Turbo)", "turbo"));
        assert!(!has_trailing_effort_suffix("Gemini Pro (Preview)", "high"));
        assert!(!has_trailing_effort_suffix(
            "Gemini 4 Hydrogen (Low)",
            "high"
        ));
        assert!(!has_trailing_effort_suffix("Gemini (Low) Preview", "low"));
        assert!(!has_trailing_effort_suffix("Gemini ()", "low"));

        let cases = [
            (
                Some("gemini-4-hydrogen"),
                "Gemini 4 Hydrogen (Low)",
                "low",
                false,
                "display_name",
                "Gemini 4 Hydrogen (Low)",
            ),
            (
                Some("gemini-4-hydrogen"),
                "Gemini 4 Hydrogen (Low)",
                "low",
                true,
                "display_name",
                "Gemini 4 Hydrogen (Low)",
            ),
            (
                Some("gemini-carbon"),
                "Gemini Carbon (M)",
                "medium",
                false,
                "display_name",
                "Gemini Carbon (M)",
            ),
            (
                Some("gemini-carbon"),
                "Gemini Carbon (M)",
                "medium",
                true,
                "display_name",
                "Gemini Carbon (M)",
            ),
            (
                Some("gemini-pro-preview"),
                "Gemini Pro (Preview)",
                "high",
                false,
                "display_name",
                "Gemini Pro (Preview) (high)",
            ),
            (
                Some("gemini-pro-preview"),
                "Gemini Pro (Preview)",
                "high",
                true,
                "display_name",
                "Gemini Pro (Preview) (H)",
            ),
            (
                Some("gemini-4-hydrogen"),
                "Gemini 4 Hydrogen (Low)",
                "low",
                true,
                "id",
                "gemini-4-hydrogen (L)",
            ),
            (
                Some("gemini-4-hydrogen"),
                "Gemini 4 Hydrogen (Low)",
                "high",
                false,
                "display_name",
                "Gemini 4 Hydrogen (Low) (high)",
            ),
        ];

        for (id, display_name, effort, short_effort, name_source, expected) in cases {
            let ctx = RenderContext::new(
                StdinPayload {
                    model: Some(ModelPayload {
                        id: id.map(str::to_owned),
                        display_name: Some(display_name.to_owned()),
                        effort: Some(effort.to_owned()),
                        ..ModelPayload::default()
                    }),
                    ..StdinPayload::default()
                },
                PayloadDecodeStatus::Valid,
                0,
            );
            let mut inst = WidgetInstance::new(widget_ids::MODEL);
            inst.options
                .insert("short_effort".to_owned(), json!(short_effort));
            inst.options
                .insert("name_source".to_owned(), json!(name_source));
            assert_eq!(
                ModelWidget
                    .render(&ctx, &inst, &globals, RenderEvalOptions::default())
                    .plain_text(),
                expected,
                "display_name={display_name} effort={effort} short_effort={short_effort} name_source={name_source}"
            );
        }
    }
}
