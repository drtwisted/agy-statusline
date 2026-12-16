//! Token counters, dynamic multi-bucket quota, and USD session cost widgets (`A6`, `A7`, `A8`).

use std::cmp::Ordering;

use crate::config::{GlobalConfig, HideCondition, WidgetInstance, widget_ids};
use crate::ingest::{QuotaBucketPayload, RenderContext};
use crate::widgets::catalog::{
    clean_non_empty, has_explicit_label_override, push_icon_prefix, push_label_prefix,
    sanitize_span_text,
};
use crate::widgets::contract::{
    OutputSpan, RenderEvalOptions, RenderedSegment, Severity, Widget, WidgetCapabilities,
    WidgetCategory, WidgetDescriptor, WidgetOutput, effective_raw,
};
use crate::widgets::format::{
    effective_number_format, format_currency_usd, format_duration_secs, format_f64, format_percent,
    format_u64,
};
use crate::widgets::hide::{HideSignals, should_hide};
use crate::widgets::options::{
    EnumVariant, ICON_OPTION, OptionBag, OptionDefault, OptionDescriptor, OptionKind,
};
use crate::widgets::registry::WidgetRegistry;

pub(crate) fn register(registry: &mut WidgetRegistry) {
    registry
        .register(TokensWidget)
        .expect("tokens ID must be unique");
    registry
        .register(QuotaWidget)
        .expect("quota ID must be unique");
    registry
        .register(CostWidget)
        .expect("cost ID must be unique");
}

static BUDGET_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::Zero,
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

// ---------------------------------------------------------------------------
// tokens
// ---------------------------------------------------------------------------

static TOKEN_MODES: &[EnumVariant] = &[
    EnumVariant {
        value: "split",
        label: "Split (In/Out)",
        description: "Show input and output tokens separately (with optional cached count).",
    },
    EnumVariant {
        value: "total",
        label: "Total",
        description: "Show combined input + output token total.",
    },
    EnumVariant {
        value: "input",
        label: "Input Only",
        description: "Show only input tokens.",
    },
    EnumVariant {
        value: "output",
        label: "Output Only",
        description: "Show only output tokens.",
    },
    EnumVariant {
        value: "cached",
        label: "Cached Only",
        description: "Show prompt-cache read input tokens.",
    },
];

static TOKEN_SCOPES: &[EnumVariant] = &[
    EnumVariant {
        value: "cumulative",
        label: "Cumulative Session",
        description: "Use session-wide cumulative total_input_tokens / total_output_tokens.",
    },
    EnumVariant {
        value: "current_turn",
        label: "Current Turn",
        description: "Use latest-turn current_usage token breakdown.",
    },
];

static TOKENS_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "mode",
        label: "Display Mode",
        description: "Choose split, total, input, output, or cached token display.",
        kind: OptionKind::Enum {
            variants: TOKEN_MODES,
        },
        default: OptionDefault::Text("split"),
    },
    OptionDescriptor {
        key: "scope",
        label: "Token Scope",
        description: "Read cumulative session totals or latest-turn current_usage counters.",
        kind: OptionKind::Enum {
            variants: TOKEN_SCOPES,
        },
        default: OptionDefault::Text("cumulative"),
    },
    OptionDescriptor {
        key: "show_cached",
        label: "Show Cached in Split",
        description: "Append non-zero cache-read token count when mode is 'split'.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(false),
    },
];

static TOKENS_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::TOKENS,
    display_name: "Tokens",
    description: "Displays session or turn input, output, and cached token counts.",
    category: WidgetCategory::UsageBudget,
    keywords: &["tokens", "input", "output", "cached", "usage", "llm"],
    options: TOKENS_OPTIONS,
    supported_hide_conditions: BUDGET_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_dim_parens: true,
        supports_number_format: true,
        ..WidgetCapabilities::NONE
    },
};

/// Token count breakdown widget (`A6`).
pub struct TokensWidget;

impl Widget for TokensWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &TOKENS_DESCRIPTOR
    }

    fn default_label(&self, instance: &WidgetInstance) -> &'static str {
        let bag = OptionBag::from_instance(instance);
        match bag.get_enum(
            "mode",
            &["split", "total", "input", "output", "cached"],
            "split",
        ) {
            "total" => "tok",
            "input" => "in",
            "output" => "out",
            "cached" => "cached",
            _ => "",
        }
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
        let mode = bag.get_enum(
            "mode",
            &["split", "total", "input", "output", "cached"],
            "split",
        );
        let scope = bag.get_enum("scope", &["cumulative", "current_turn"], "cumulative");
        let show_cached = bag.get_bool("show_cached", false);

        let cw = ctx.payload.context_window.as_ref();
        let cu = cw.and_then(|c| c.current_usage.as_ref());

        let (input, output, cached) = if scope == "current_turn" {
            (
                cu.and_then(|u| u.input_tokens),
                cu.and_then(|u| u.output_tokens),
                cu.and_then(|u| u.cache_read_input_tokens),
            )
        } else {
            (
                cw.and_then(|c| c.total_input_tokens),
                cw.and_then(|c| c.total_output_tokens),
                cu.and_then(|u| u.cache_read_input_tokens),
            )
        };

        let no_data = match mode {
            "input" => input.is_none(),
            "output" => output.is_none(),
            "cached" => cached.is_none(),
            _ => input.is_none() && output.is_none(),
        };

        let in_val = input.unwrap_or(0);
        let out_val = output.unwrap_or(0);
        let cached_val = cached.unwrap_or(0);
        let total_val = in_val.saturating_add(out_val);

        let is_zero = !no_data
            && match mode {
                "input" => in_val == 0,
                "output" => out_val == 0,
                "cached" => cached_val == 0,
                "total" => total_val == 0,
                _ => in_val == 0 && out_val == 0 && (!show_cached || cached_val == 0),
            };

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = no_data;
        signals.is_empty = no_data;
        signals.is_zero = is_zero;

        if should_hide(&instance.hide_when, signals, eval) || no_data {
            return WidgetOutput::Hidden;
        }

        let mut spans = Vec::new();
        push_icon_prefix(&mut spans, bag, raw_mode);
        push_label_prefix(self, &mut spans, instance, globals);

        match mode {
            "total" => {
                spans.push(OutputSpan::value(format_u64(total_val, nf)));
            }
            "input" => {
                spans.push(OutputSpan::value(format_u64(in_val, nf)));
            }
            "output" => {
                spans.push(OutputSpan::value(format_u64(out_val, nf)));
            }
            "cached" => {
                spans.push(OutputSpan::value(format_u64(cached_val, nf)));
            }
            _ => {
                let in_str = format_u64(in_val, nf);
                let out_str = format_u64(out_val, nf);
                if raw_mode {
                    spans.push(OutputSpan::value(format!("{in_str}/{out_str}")));
                    if show_cached && cached_val > 0 {
                        spans.push(OutputSpan::muted(format!(
                            "/{}",
                            format_u64(cached_val, nf)
                        )));
                    }
                } else {
                    spans.push(OutputSpan::label("in:"));
                    spans.push(OutputSpan::value(in_str));
                    spans.push(OutputSpan::normal(" "));
                    spans.push(OutputSpan::label("out:"));
                    spans.push(OutputSpan::value(out_str));
                    if show_cached && cached_val > 0 {
                        spans.push(OutputSpan::normal(" "));
                        spans.push(OutputSpan::paren("("));
                        spans.push(OutputSpan::muted(format!(
                            "cached:{}",
                            format_u64(cached_val, nf)
                        )));
                        spans.push(OutputSpan::paren(")"));
                    }
                }
            }
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(Severity::Normal))
    }
}

// ---------------------------------------------------------------------------
// quota
// ---------------------------------------------------------------------------

static QUOTA_SELECTIONS: &[EnumVariant] = &[
    EnumVariant {
        value: "active_model",
        label: "Active Model",
        description: "Match payload.model.id (case-insensitive fallback), else lowest remaining.",
    },
    EnumVariant {
        value: "lowest_remaining",
        label: "Lowest Remaining",
        description: "Pick the lowest remaining non-disabled quota bucket deterministically.",
    },
    EnumVariant {
        value: "specific",
        label: "Specific Bucket",
        description: "Show only the bucket matching the configured 'bucket' option key.",
    },
    EnumVariant {
        value: "all",
        label: "All Buckets",
        description: "Render a compact sorted summary across up to max_buckets entries.",
    },
];

static QUOTA_UNITS: &[EnumVariant] = &[
    EnumVariant {
        value: "percent",
        label: "Percentage",
        description: "Format remaining quota as a percentage (0%..100%).",
    },
    EnumVariant {
        value: "amount",
        label: "Remaining Amount",
        description: "Format remaining quota units using E6 number formatting.",
    },
];

static QUOTA_BUCKET_NAME_MODES: &[EnumVariant] = &[
    EnumVariant {
        value: "auto",
        label: "Auto",
        description: "Show bucket label in 'all' mode or when 'active_model' fell back.",
    },
    EnumVariant {
        value: "always",
        label: "Always",
        description: "Always include the bucket key label.",
    },
    EnumVariant {
        value: "never",
        label: "Never",
        description: "Never include the bucket key label.",
    },
];

static QUOTA_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "selection",
        label: "Bucket Selection",
        description: "How quota buckets are chosen from payload.quota.",
        kind: OptionKind::Enum {
            variants: QUOTA_SELECTIONS,
        },
        default: OptionDefault::Text("active_model"),
    },
    OptionDescriptor {
        key: "bucket",
        label: "Specific Bucket Key",
        description: "Target bucket key used when selection is 'specific'.",
        kind: OptionKind::Text {
            placeholder: "claude-opus-4-1",
            max_len: Some(64),
        },
        default: OptionDefault::Text(""),
    },
    OptionDescriptor {
        key: "max_buckets",
        label: "Max Buckets",
        description: "Maximum buckets displayed when selection is 'all' (1..=8).",
        kind: OptionKind::Int {
            min: 1,
            max: 8,
            step: 1,
        },
        default: OptionDefault::Int(3),
    },
    OptionDescriptor {
        key: "unit",
        label: "Display Unit",
        description: "Show remaining quota as percentage or raw remaining amount.",
        kind: OptionKind::Enum {
            variants: QUOTA_UNITS,
        },
        default: OptionDefault::Text("percent"),
    },
    OptionDescriptor {
        key: "show_reset",
        label: "Show Reset Countdown",
        description: "Append formatted reset_in_seconds countdown in parentheses.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
    OptionDescriptor {
        key: "show_bucket_name",
        label: "Show Bucket Name",
        description: "Control whether the quota bucket key label is displayed.",
        kind: OptionKind::Enum {
            variants: QUOTA_BUCKET_NAME_MODES,
        },
        default: OptionDefault::Text("auto"),
    },
    OptionDescriptor {
        key: "warn_percent",
        label: "Warning Remaining (%)",
        description: "Remaining percentage at or below which severity becomes Warning.",
        kind: OptionKind::Int {
            min: 1,
            max: 100,
            step: 5,
        },
        default: OptionDefault::Int(30),
    },
    OptionDescriptor {
        key: "critical_percent",
        label: "Critical Remaining (%)",
        description: "Remaining percentage at or below which severity becomes Critical.",
        kind: OptionKind::Int {
            min: 1,
            max: 100,
            step: 5,
        },
        default: OptionDefault::Int(10),
    },
];

static QUOTA_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::QUOTA,
    display_name: "Quota",
    description: "Displays dynamic per-model or aggregate remaining quota buckets and reset timers.",
    category: WidgetCategory::UsageBudget,
    keywords: &["quota", "bucket", "limit", "remaining", "reset", "rate"],
    options: QUOTA_OPTIONS,
    supported_hide_conditions: BUDGET_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_dim_parens: true,
        supports_number_format: true,
        ..WidgetCapabilities::NONE
    },
};

/// Dynamic multi-bucket quota widget (`A7`).
pub struct QuotaWidget;

impl Widget for QuotaWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &QUOTA_DESCRIPTOR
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
        let selection = bag.get_enum(
            "selection",
            &["active_model", "lowest_remaining", "specific", "all"],
            "active_model",
        );
        let unit = bag.get_enum("unit", &["percent", "amount"], "percent");
        let show_reset = bag.get_bool("show_reset", true);
        let show_bucket_name =
            bag.get_enum("show_bucket_name", &["auto", "always", "never"], "auto");
        let max_buckets = usize::try_from(bag.get_int("max_buckets", 1, 8, 3)).unwrap_or(3);
        let warn_pct = bag.get_int("warn_percent", 1, 100, 30) as f64;
        let crit_pct = bag.get_int("critical_percent", 1, 100, 10) as f64;

        let buckets: Vec<NormalizedBucket<'_>> = ctx
            .payload
            .quota
            .iter()
            .map(|(k, v)| NormalizedBucket::from_payload(k.as_str(), v))
            .collect();

        let (selected, fell_back) = match selection {
            "specific" => {
                let target = clean_non_empty(bag.get_non_empty_str("bucket"));
                match target.as_deref().and_then(|t| find_bucket(&buckets, t)) {
                    Some(b) => (vec![b], false),
                    None => (Vec::new(), false),
                }
            }
            "lowest_remaining" => match pick_lowest_remaining(&buckets) {
                Some(b) => (vec![b], false),
                None => (Vec::new(), false),
            },
            "all" => (buckets.iter().take(max_buckets).copied().collect(), false),
            _ => {
                let model_id =
                    clean_non_empty(ctx.payload.model.as_ref().and_then(|m| m.id.as_deref()));
                if let Some(matched) = model_id.as_deref().and_then(|id| find_bucket(&buckets, id))
                {
                    (vec![matched], false)
                } else if let Some(lowest) = pick_lowest_remaining(&buckets) {
                    (vec![lowest], true)
                } else {
                    (Vec::new(), false)
                }
            }
        };

        let no_data = selected.is_empty();
        let is_zero = !no_data && selected.iter().all(NormalizedBucket::is_exhausted);

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = no_data;
        signals.is_empty = no_data;
        signals.is_zero = is_zero;

        if should_hide(&instance.hide_when, signals, eval) || no_data {
            return WidgetOutput::Hidden;
        }

        let mut include_name = match show_bucket_name {
            "always" => true,
            "never" => false,
            _ => selection == "all" || fell_back,
        };
        if has_explicit_label_override(instance)
            && selected.len() == 1
            && show_bucket_name == "auto"
        {
            include_name = false;
        }

        let mut overall_severity = Severity::Normal;
        let mut spans = Vec::new();
        push_icon_prefix(&mut spans, bag, raw_mode);
        push_label_prefix(self, &mut spans, instance, globals);

        for (idx, bucket) in selected.iter().enumerate() {
            if idx > 0 {
                spans.push(OutputSpan::muted(" | "));
            }
            let sev = bucket.severity(warn_pct, crit_pct);
            overall_severity = max_severity(overall_severity, sev);

            if include_name {
                let clean_key = sanitize_span_text(bucket.key);
                spans.push(OutputSpan::label(format!("{clean_key}: ")));
            }

            let value_text = match unit {
                "amount" => {
                    if let Some(amt) = bucket.remaining_amount {
                        format_f64(amt, nf)
                    } else if let Some(frac) = bucket.remaining_fraction {
                        format_percent(frac * 100.0, nf)
                    } else if bucket.disabled {
                        "disabled".to_owned()
                    } else {
                        "--".to_owned()
                    }
                }
                _ => {
                    if let Some(frac) = bucket.remaining_fraction {
                        format_percent(frac * 100.0, nf)
                    } else if let Some(amt) = bucket.remaining_amount {
                        format_f64(amt, nf)
                    } else if bucket.disabled {
                        "disabled".to_owned()
                    } else {
                        "--".to_owned()
                    }
                }
            };
            spans.push(OutputSpan::value(value_text.as_str()));

            let mut details = Vec::new();
            if bucket.disabled && value_text != "disabled" {
                details.push("disabled".to_owned());
            }
            if show_reset && let Some(secs) = bucket.reset_in_seconds {
                details.push(format_duration_secs(secs));
            }
            if !details.is_empty() {
                spans.push(OutputSpan::normal(" "));
                spans.push(OutputSpan::paren("("));
                spans.push(OutputSpan::muted(details.join(", ")));
                spans.push(OutputSpan::paren(")"));
            }
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(overall_severity))
    }
}

#[derive(Debug, Clone, Copy)]
struct NormalizedBucket<'a> {
    key: &'a str,
    remaining_fraction: Option<f64>,
    remaining_amount: Option<f64>,
    reset_in_seconds: Option<u64>,
    disabled: bool,
}

impl<'a> NormalizedBucket<'a> {
    fn from_payload(key: &'a str, payload: &QuotaBucketPayload) -> Self {
        let remaining_fraction = payload
            .remaining_fraction
            .filter(|v| v.is_finite())
            .map(|v| normalize_zero(v.clamp(0.0, 1.0)));
        let remaining_amount = payload
            .remaining_amount
            .filter(|v| v.is_finite())
            .map(|v| normalize_zero(v.max(0.0)));
        Self {
            key,
            remaining_fraction,
            remaining_amount,
            reset_in_seconds: payload.reset_in_seconds,
            disabled: payload.disabled == Some(true),
        }
    }

    fn is_exhausted(&self) -> bool {
        if let Some(frac) = self.remaining_fraction {
            frac == 0.0
        } else if let Some(amt) = self.remaining_amount {
            amt == 0.0
        } else {
            self.disabled
        }
    }

    fn severity(&self, warn_pct: f64, crit_pct: f64) -> Severity {
        if self.disabled {
            return Severity::Critical;
        }
        if let Some(frac) = self.remaining_fraction {
            let rem_pct = frac * 100.0;
            if rem_pct == 0.0 || rem_pct <= crit_pct {
                return Severity::Critical;
            }
            if rem_pct <= warn_pct {
                return Severity::Warning;
            }
            return Severity::Normal;
        }
        if let Some(amt) = self.remaining_amount
            && amt == 0.0
        {
            return Severity::Critical;
        }
        Severity::Normal
    }
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn find_bucket<'a>(buckets: &[NormalizedBucket<'a>], target: &str) -> Option<NormalizedBucket<'a>> {
    if let Some(&exact) = buckets.iter().find(|b| b.key == target) {
        return Some(exact);
    }
    buckets
        .iter()
        .find(|b| b.key.eq_ignore_ascii_case(target))
        .copied()
}

fn pick_lowest_remaining<'a>(buckets: &[NormalizedBucket<'a>]) -> Option<NormalizedBucket<'a>> {
    let any_enabled = buckets.iter().any(|b| !b.disabled);
    buckets
        .iter()
        .filter(|b| !any_enabled || !b.disabled)
        .min_by(|a, b| compare_buckets(**a, **b))
        .copied()
}

fn compare_buckets(a: NormalizedBucket<'_>, b: NormalizedBucket<'_>) -> Ordering {
    compare_opt_f64(a.remaining_fraction, b.remaining_fraction)
        .then_with(|| compare_opt_f64(a.remaining_amount, b.remaining_amount))
        .then_with(|| a.key.cmp(b.key))
}

fn compare_opt_f64(a: Option<f64>, b: Option<f64>) -> Ordering {
    match (a, b) {
        (Some(lhs), Some(rhs)) => lhs.total_cmp(&rhs),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

const fn severity_rank(severity: Severity) -> u8 {
    match severity {
        Severity::Normal => 0,
        Severity::Success => 1,
        Severity::Info => 2,
        Severity::Warning => 3,
        Severity::Critical => 4,
    }
}

const fn max_severity(lhs: Severity, rhs: Severity) -> Severity {
    if severity_rank(rhs) > severity_rank(lhs) {
        rhs
    } else {
        lhs
    }
}

// ---------------------------------------------------------------------------
// cost
// ---------------------------------------------------------------------------

static COST_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "show_subagent",
        label: "Show Subagent Cost",
        description: "Append non-zero subagent USD breakdown in parentheses.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(false),
    },
    OptionDescriptor {
        key: "show_estimated_tilde",
        label: "Show Estimated Marker",
        description: "Prefix estimated costs with '~' when payload.cost.estimated is true.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
];

static COST_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::COST,
    display_name: "Cost",
    description: "Displays session USD cost with optional estimated marker and subagent breakdown.",
    category: WidgetCategory::UsageBudget,
    keywords: &["cost", "usd", "spend", "billing", "price", "money"],
    options: COST_OPTIONS,
    supported_hide_conditions: BUDGET_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_dim_parens: true,
        supports_number_format: true,
        ..WidgetCapabilities::NONE
    },
};

/// Session USD cost widget (`A8`).
pub struct CostWidget;

impl Widget for CostWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &COST_DESCRIPTOR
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
        let show_subagent = bag.get_bool("show_subagent", false);
        let show_estimated_tilde = bag.get_bool("show_estimated_tilde", true);

        let cost = ctx.payload.cost.as_ref();
        let total_usd = cost.and_then(|c| c.total_usd).filter(|v| v.is_finite());
        let subagent_usd = cost.and_then(|c| c.subagent_usd).filter(|v| v.is_finite());
        let estimated = cost.and_then(|c| c.estimated) == Some(true);

        let no_data = cost.is_none() || total_usd.is_none();
        let is_zero = total_usd.is_some_and(|v| v.abs() < 1e-9);

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = no_data;
        signals.is_empty = no_data;
        signals.is_zero = is_zero;

        if should_hide(&instance.hide_when, signals, eval) || no_data {
            return WidgetOutput::Hidden;
        }
        let Some(total) = total_usd else {
            return WidgetOutput::Hidden;
        };

        let mut spans = Vec::new();
        push_icon_prefix(&mut spans, bag, raw_mode);
        push_label_prefix(self, &mut spans, instance, globals);

        let prefix = if show_estimated_tilde && estimated {
            "~"
        } else {
            ""
        };
        spans.push(OutputSpan::value(format!(
            "{prefix}{}",
            format_currency_usd(total, nf)
        )));

        if show_subagent
            && let Some(sub) = subagent_usd
            && sub.abs() >= 1e-9
        {
            spans.push(OutputSpan::normal(" "));
            spans.push(OutputSpan::paren("("));
            spans.push(OutputSpan::muted(format!(
                "sub: {}",
                format_currency_usd(sub, nf)
            )));
            spans.push(OutputSpan::paren(")"));
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(Severity::Normal))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::*;
    use crate::config::{NumberFormatConfig, NumberFormatMode};
    use crate::ingest::{
        ContextWindowPayload, CostPayload, ModelPayload, PayloadDecodeStatus, StdinPayload,
    };
    use crate::widgets::SpanRole;
    use crate::widgets::mocks::MockScenario;

    #[test]
    fn tokens_widget_supports_all_modes_scopes_and_zero_hiding() {
        let ctx = MockScenario::Working.build_context();
        let globals = GlobalConfig::default();

        let split_out = TokensWidget.render(
            &ctx,
            &WidgetInstance::new(widget_ids::TOKENS),
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(split_out.plain_text(), "in:64.2k out:9.8k");

        let mut cached_inst = WidgetInstance::new(widget_ids::TOKENS);
        cached_inst
            .options
            .insert("show_cached".to_owned(), json!(true));
        cached_inst
            .options
            .insert("scope".to_owned(), json!("current_turn"));
        assert_eq!(
            TokensWidget
                .render(&ctx, &cached_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "in:46k out:3.4k (cached:24k)"
        );

        let mut total_inst = WidgetInstance::new(widget_ids::TOKENS);
        total_inst.options.insert("mode".to_owned(), json!("total"));
        total_inst.number_format = Some(NumberFormatConfig {
            mode: NumberFormatMode::Precise,
            decimals: None,
        });
        assert_eq!(
            TokensWidget
                .render(&ctx, &total_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "tok 74000"
        );

        // Zero hiding
        let zero_ctx = RenderContext::new(
            StdinPayload {
                context_window: Some(ContextWindowPayload {
                    total_input_tokens: Some(0),
                    total_output_tokens: Some(0),
                    ..ContextWindowPayload::default()
                }),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        let hide_zero_inst =
            WidgetInstance::new(widget_ids::TOKENS).with_hide_when(vec![HideCondition::Zero]);
        assert!(
            TokensWidget
                .render(
                    &zero_ctx,
                    &hide_zero_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );
    }

    #[test]
    fn quota_widget_handles_dynamic_modes_tie_breaking_clamping_and_disabled() {
        let globals = GlobalConfig::default();

        let mut quota = BTreeMap::new();
        quota.insert(
            "beta-model".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.40),
                remaining_amount: Some(400.0),
                reset_in_seconds: Some(3_600),
                disabled: Some(false),
                ..QuotaBucketPayload::default()
            },
        );
        quota.insert(
            "alpha-model".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.40),
                remaining_amount: Some(400.0),
                reset_in_seconds: Some(7_200),
                disabled: Some(false),
                ..QuotaBucketPayload::default()
            },
        );
        quota.insert(
            "exhausted-model".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(-0.2),
                remaining_amount: Some(0.0),
                reset_in_seconds: Some(600),
                disabled: Some(true),
                ..QuotaBucketPayload::default()
            },
        );

        let ctx = RenderContext::new(
            StdinPayload {
                model: Some(ModelPayload {
                    id: Some("missing-active".to_owned()),
                    ..ModelPayload::default()
                }),
                quota,
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );

        // active_model misses "missing-active" -> falls back to lowest non-disabled with tie-break "alpha-model" < "beta-model"
        let active_out = QuotaWidget.render(
            &ctx,
            &WidgetInstance::new(widget_ids::QUOTA),
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(active_out.plain_text(), "alpha-model: 40% (2h)");
        assert_eq!(active_out.as_segment().unwrap().severity, Severity::Normal);

        // specific case-insensitive match on disabled bucket -> Critical
        let mut spec_inst = WidgetInstance::new(widget_ids::QUOTA);
        spec_inst
            .options
            .insert("selection".to_owned(), json!("specific"));
        spec_inst
            .options
            .insert("bucket".to_owned(), json!("EXHAUSTED-MODEL"));
        let spec_out = QuotaWidget.render(&ctx, &spec_inst, &globals, RenderEvalOptions::default());
        assert_eq!(spec_out.plain_text(), "0% (disabled, 10m)");
        assert_eq!(spec_out.as_segment().unwrap().severity, Severity::Critical);

        // all mode capped by max_buckets=2
        let mut all_inst = WidgetInstance::new(widget_ids::QUOTA);
        all_inst
            .options
            .insert("selection".to_owned(), json!("all"));
        all_inst.options.insert("max_buckets".to_owned(), json!(2));
        all_inst
            .options
            .insert("show_reset".to_owned(), json!(false));
        let all_out = QuotaWidget.render(&ctx, &all_inst, &globals, RenderEvalOptions::default());
        assert_eq!(all_out.plain_text(), "alpha-model: 40% | beta-model: 40%");
    }

    #[test]
    fn cost_widget_formats_estimated_subagent_and_zero_hiding() {
        let globals = GlobalConfig::default();
        let ctx = RenderContext::new(
            StdinPayload {
                cost: Some(CostPayload {
                    total_usd: Some(4.86),
                    subagent_usd: Some(1.24),
                    estimated: Some(true),
                    ..CostPayload::default()
                }),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );

        let mut inst = WidgetInstance::new(widget_ids::COST);
        inst.options.insert("show_subagent".to_owned(), json!(true));
        let out = CostWidget.render(&ctx, &inst, &globals, RenderEvalOptions::default());
        assert_eq!(out.plain_text(), "~$4.86 (sub: $1.24)");
        assert!(
            out.as_segment()
                .unwrap()
                .spans
                .iter()
                .any(|s| s.role == SpanRole::Paren)
        );

        let zero_ctx = RenderContext::new(
            StdinPayload {
                cost: Some(CostPayload {
                    total_usd: Some(0.0),
                    subagent_usd: None,
                    estimated: Some(false),
                    ..CostPayload::default()
                }),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        let hide_zero =
            WidgetInstance::new(widget_ids::COST).with_hide_when(vec![HideCondition::Zero]);
        assert!(
            CostWidget
                .render(
                    &zero_ctx,
                    &hide_zero,
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );
    }

    #[test]
    fn budget_widgets_configurable_labels_tokens_modes_and_quota_override() {
        let globals = GlobalConfig::default();
        let working = MockScenario::Working.build_context();

        assert!(TokensWidget.descriptor().capabilities.supports_label);
        assert!(QuotaWidget.descriptor().capabilities.supports_label);
        assert!(CostWidget.descriptor().capabilities.supports_label);

        // tokens mode-aware default_label + outer prefix in split mode + raw suppression.
        for (mode, expected_default) in [
            ("split", ""),
            ("total", "tok"),
            ("input", "in"),
            ("output", "out"),
            ("cached", "cached"),
        ] {
            let mut inst = WidgetInstance::new(widget_ids::TOKENS);
            inst.options.insert("mode".to_owned(), json!(mode));
            assert_eq!(TokensWidget.default_label(&inst), expected_default);
        }

        let split_labeled = WidgetInstance::new(widget_ids::TOKENS).with_label("T");
        assert_eq!(
            TokensWidget
                .render(
                    &working,
                    &split_labeled,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "T in:64.2k out:9.8k"
        );
        let split_hidden = WidgetInstance::new(widget_ids::TOKENS).with_label("");
        assert_eq!(
            TokensWidget
                .render(
                    &working,
                    &split_hidden,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "in:64.2k out:9.8k"
        );

        let mut total_hidden = WidgetInstance::new(widget_ids::TOKENS).with_label("");
        total_hidden
            .options
            .insert("mode".to_owned(), json!("total"));
        assert_eq!(
            TokensWidget
                .render(
                    &working,
                    &total_hidden,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "74k"
        );

        // quota explicit label suppresses single-bucket auto fallback raw bucket key while keeping Wave 5 defaults.
        let mut fallback_quota = BTreeMap::new();
        fallback_quota.insert(
            "gemini-2.5-pro".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.42),
                ..QuotaBucketPayload::default()
            },
        );
        let fallback_ctx = RenderContext::new(
            StdinPayload {
                model: Some(ModelPayload {
                    id: Some("claude-opus-4-1".to_owned()),
                    ..ModelPayload::default()
                }),
                quota: fallback_quota,
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        let quota_default = WidgetInstance::new(widget_ids::QUOTA);
        assert_eq!(
            QuotaWidget
                .render(
                    &fallback_ctx,
                    &quota_default,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "gemini-2.5-pro: 42%"
        );
        assert_eq!(
            QuotaWidget
                .render(
                    &fallback_ctx,
                    &quota_default.clone().with_label("5h"),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "5h 42%"
        );
        assert_eq!(
            QuotaWidget
                .render(
                    &fallback_ctx,
                    &quota_default.with_label(""),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "42%"
        );

        // show_bucket_name = "always" keeps the bucket key even with an explicit label.
        let mut always_labeled = WidgetInstance::new(widget_ids::QUOTA).with_label("5h");
        always_labeled
            .options
            .insert("show_bucket_name".to_owned(), json!("always"));
        assert_eq!(
            QuotaWidget
                .render(
                    &fallback_ctx,
                    &always_labeled,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "5h gemini-2.5-pro: 42%"
        );

        // cost honors WidgetInstance.label.
        assert_eq!(
            CostWidget
                .render(
                    &working,
                    &WidgetInstance::new(widget_ids::COST).with_label("$"),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "$ ~$1.42"
        );
    }
}
