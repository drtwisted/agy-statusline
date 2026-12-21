//! Token counters, dynamic multi-bucket quota, and USD session cost widgets (`A6`, `A7`, `A8`).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde_json::Value;

use crate::config::{GlobalConfig, HideCondition, WidgetInstance, widget_ids};
use crate::ingest::{ModelPayload, QuotaBucketPayload, RenderContext};
use crate::widgets::catalog::{
    clean_non_empty, push_icon_prefix, push_label_prefix, sanitize_span_text,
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

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f1c0}")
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

        if should_hide(&instance.hide_when, signals, eval.clone()) || no_data {
            return WidgetOutput::Hidden;
        }

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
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
        description: "Match payload.model.id, then Gemini/3P family in window, else lowest remaining.",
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

static QUOTA_WINDOWS: &[EnumVariant] = &[
    EnumVariant {
        value: "5h",
        label: "5-Hour Window",
        description: "Filter to *-5h buckets and hide if absent on windowed payloads.",
    },
    EnumVariant {
        value: "weekly",
        label: "Weekly Window",
        description: "Filter to *-weekly / *-7d buckets and hide if absent on windowed payloads.",
    },
    EnumVariant {
        value: "any",
        label: "Any Window",
        description: "Keep all windows and pick lowest remaining in the active family.",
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
        description: "Omit tags on single buckets; show humanized tags in 'all' mode.",
    },
    EnumVariant {
        value: "human",
        label: "Humanized",
        description: "Always show humanized <Family> <Window> tags (raw key for unknown keys).",
    },
    EnumVariant {
        value: "raw",
        label: "Raw Key",
        description: "Always show sanitized raw payload bucket keys (legacy alias: 'always').",
    },
    EnumVariant {
        value: "never",
        label: "Never",
        description: "Never show per-bucket name tags.",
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
        key: "window",
        label: "Quota Window",
        description: "\"5h\"/\"weekly\" filter matching windows and hide if absent on windowed payloads; \"any\" picks lowest remaining in active family.",
        kind: OptionKind::Enum {
            variants: QUOTA_WINDOWS,
        },
        default: OptionDefault::Text("5h"),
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
        description: "Control per-bucket tags: 'auto', 'human', 'raw' (or legacy 'always'), or 'never'.",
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

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f252}")
    }

    fn default_label(&self, instance: &WidgetInstance) -> &'static str {
        let bag = OptionBag::from_instance(instance);
        let selection = bag.get_enum(
            "selection",
            &["active_model", "lowest_remaining", "specific", "all"],
            "active_model",
        );
        let window = bag.get_enum("window", &["5h", "weekly", "any"], "5h");

        match selection {
            "specific" => {
                let target = clean_non_empty(bag.get_non_empty_str("bucket"));
                match target.as_deref().and_then(classify_bucket_window) {
                    Some(QuotaWindow::FiveHour) => "5h",
                    Some(QuotaWindow::Weekly) => "7d",
                    None => "quota",
                }
            }
            "all" => match window {
                "5h" => "5h",
                "weekly" => "7d",
                _ => "",
            },
            _ => match window {
                "5h" => "5h",
                "weekly" => "7d",
                _ => "quota",
            },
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
        let selection = bag.get_enum(
            "selection",
            &["active_model", "lowest_remaining", "specific", "all"],
            "active_model",
        );
        let window = bag.get_enum("window", &["5h", "weekly", "any"], "5h");
        let unit = bag.get_enum("unit", &["percent", "amount"], "percent");
        let show_reset = bag.get_bool("show_reset", true);
        let show_bucket_name = match bag.get_enum(
            "show_bucket_name",
            &["auto", "human", "raw", "always", "never"],
            "auto",
        ) {
            // Transparent backward-compatible alias for legacy schemaVersion: 1 configs.
            "always" => "raw",
            other => other,
        };
        let max_buckets = usize::try_from(bag.get_int("max_buckets", 1, 8, 3)).unwrap_or(3);
        let warn_pct = bag.get_int("warn_percent", 1, 100, 30) as f64;
        let crit_pct = bag.get_int("critical_percent", 1, 100, 10) as f64;

        let buckets: Vec<NormalizedBucket<'_>> = ctx
            .payload
            .quota
            .iter()
            .map(|(k, v)| NormalizedBucket::from_payload(k.as_str(), v))
            .collect();
        let candidates = filter_buckets_by_window(&buckets, selection, window);

        let selected: Vec<NormalizedBucket<'_>> = match selection {
            "specific" => {
                let target = clean_non_empty(bag.get_non_empty_str("bucket"));
                target
                    .as_deref()
                    .and_then(|t| find_bucket(&candidates, t))
                    .into_iter()
                    .collect()
            }
            "lowest_remaining" => pick_lowest_remaining(&candidates).into_iter().collect(),
            "all" => candidates.iter().take(max_buckets).copied().collect(),
            _ => select_active_model_bucket(ctx.payload.model.as_ref(), &candidates)
                .into_iter()
                .collect(),
        };

        let no_data = selected.is_empty();
        let is_zero = !no_data && selected.iter().all(NormalizedBucket::is_exhausted);

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = no_data;
        signals.is_empty = no_data;
        signals.is_zero = is_zero;

        if should_hide(&instance.hide_when, signals, eval.clone()) || no_data {
            return WidgetOutput::Hidden;
        }

        let mut overall_severity = Severity::Normal;
        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);

        for (idx, bucket) in selected.iter().enumerate() {
            if idx > 0 {
                spans.push(OutputSpan::muted(" | "));
            }
            let sev = bucket.severity(warn_pct, crit_pct);
            overall_severity = max_severity(overall_severity, sev);

            push_bucket_tag(&mut spans, *bucket, selection, window, show_bucket_name);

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
    window: Option<QuotaWindow>,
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
            window: classify_bucket_window(key)
                .or_else(|| classify_bucket_extra_window(&payload.extra)),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuotaWindow {
    FiveHour,
    Weekly,
}

impl QuotaWindow {
    const fn short_label(self) -> &'static str {
        match self {
            Self::FiveHour => "5h",
            Self::Weekly => "7d",
        }
    }
}

const FIVE_HOUR_MAX_RESET_SECS: u64 = 18_000;
const WINDOW_DELIMITERS: &[char] = &['-', '_', '/', ':', ' ', '\t'];
const GEMINI_FAMILY_MARKERS: &[&str] = &["gemini", "neon", "carbon", "helium", "hydrogen"];

fn starts_with_ascii_ignore_case(haystack: &str, prefix: &str) -> bool {
    haystack
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

fn contains_ascii_ignore_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let needle_bytes = needle.as_bytes();
    haystack
        .as_bytes()
        .windows(needle_bytes.len())
        .any(|win| win.eq_ignore_ascii_case(needle_bytes))
}

fn classify_window_token(token: &str) -> Option<QuotaWindow> {
    let trimmed = token.trim();
    if trimmed.eq_ignore_ascii_case("5h")
        || trimmed.eq_ignore_ascii_case("5hr")
        || trimmed.eq_ignore_ascii_case("5hour")
    {
        Some(QuotaWindow::FiveHour)
    } else if trimmed.eq_ignore_ascii_case("weekly")
        || trimmed.eq_ignore_ascii_case("7d")
        || trimmed.eq_ignore_ascii_case("week")
    {
        Some(QuotaWindow::Weekly)
    } else {
        None
    }
}

fn split_bucket_window_suffix(key: &str) -> Option<(&str, QuotaWindow)> {
    let trimmed = key.trim();
    if let Some(window) = classify_window_token(trimmed) {
        return Some(("", window));
    }
    let idx = trimmed.rfind(WINDOW_DELIMITERS)?;
    let window = classify_window_token(&trimmed[idx + 1..])?;
    let prefix = trimmed[..idx].trim_end_matches(WINDOW_DELIMITERS);
    Some((prefix, window))
}

fn classify_bucket_window(key: &str) -> Option<QuotaWindow> {
    split_bucket_window_suffix(key).map(|(_, window)| window)
}

fn classify_bucket_extra_window(extra: &BTreeMap<String, Value>) -> Option<QuotaWindow> {
    for field in ["window", "period", "interval"] {
        if let Some(raw) = extra.get(field).and_then(Value::as_str)
            && let Some(window) = classify_window_token(raw).or_else(|| classify_bucket_window(raw))
        {
            return Some(window);
        }
    }
    None
}

fn parse_known_family(raw: &str) -> Option<&'static str> {
    if raw.eq_ignore_ascii_case("gemini") {
        Some("Gemini")
    } else if raw.eq_ignore_ascii_case("3p") {
        Some("3P")
    } else {
        None
    }
}

fn parse_known_bucket_key(key: &str) -> Option<(&'static str, QuotaWindow)> {
    let (family_raw, window) = split_bucket_window_suffix(key)?;
    parse_known_family(family_raw).map(|family| (family, window))
}

fn parse_known_bucket(bucket: NormalizedBucket<'_>) -> Option<(&'static str, QuotaWindow)> {
    if let Some(parsed) = parse_known_bucket_key(bucket.key) {
        return Some(parsed);
    }
    let win = bucket.window?;
    parse_known_family(bucket.key.trim()).map(|family| (family, win))
}

fn filter_buckets_by_window<'a>(
    buckets: &[NormalizedBucket<'a>],
    selection: &str,
    window: &str,
) -> Vec<NormalizedBucket<'a>> {
    if selection == "specific" || window == "any" {
        return buckets.to_vec();
    }
    let has_windowed = buckets.iter().any(|b| b.window.is_some());
    if has_windowed {
        return match window {
            "weekly" => buckets
                .iter()
                .copied()
                .filter(|b| b.window == Some(QuotaWindow::Weekly))
                .collect(),
            _ => buckets
                .iter()
                .copied()
                .filter(|b| {
                    b.window == Some(QuotaWindow::FiveHour)
                        && b.reset_in_seconds
                            .is_none_or(|secs| secs <= FIVE_HOUR_MAX_RESET_SECS)
                })
                .collect(),
        };
    }

    match window {
        "weekly" => {
            if buckets.iter().any(|b| {
                b.reset_in_seconds
                    .is_some_and(|secs| secs > FIVE_HOUR_MAX_RESET_SECS)
            }) {
                buckets
                    .iter()
                    .copied()
                    .filter(|b| {
                        b.reset_in_seconds
                            .is_some_and(|secs| secs > FIVE_HOUR_MAX_RESET_SECS)
                    })
                    .collect()
            } else {
                buckets.to_vec()
            }
        }
        _ => buckets
            .iter()
            .copied()
            .filter(|b| {
                b.reset_in_seconds
                    .is_none_or(|secs| secs <= FIVE_HOUR_MAX_RESET_SECS)
            })
            .collect(),
    }
}

fn classify_model_family(model: Option<&ModelPayload>) -> Option<&'static str> {
    let model = model?;
    let model_name = clean_non_empty(model.id.as_deref())
        .or_else(|| clean_non_empty(model.display_name.as_deref()))?;
    if GEMINI_FAMILY_MARKERS
        .iter()
        .any(|marker| contains_ascii_ignore_case(&model_name, marker))
    {
        Some("gemini")
    } else {
        Some("3p")
    }
}

fn bucket_matches_family(key: &str, family: &str) -> bool {
    let trimmed = key.trim();
    if trimmed.eq_ignore_ascii_case(family) {
        return true;
    }
    if !starts_with_ascii_ignore_case(trimmed, family) {
        return false;
    }
    matches!(
        trimmed.as_bytes().get(family.len()).copied(),
        Some(b'-' | b'_' | b'/' | b':' | b' ')
    )
}

fn select_active_model_bucket<'a>(
    model: Option<&ModelPayload>,
    candidates: &[NormalizedBucket<'a>],
) -> Option<NormalizedBucket<'a>> {
    let model_id = clean_non_empty(model.and_then(|m| m.id.as_deref()));
    if let Some(matched) = model_id
        .as_deref()
        .and_then(|id| find_bucket(candidates, id))
    {
        return Some(matched);
    }
    if let Some(family) = classify_model_family(model) {
        let family_buckets: Vec<NormalizedBucket<'_>> = candidates
            .iter()
            .copied()
            .filter(|b| bucket_matches_family(b.key, family))
            .collect();
        if let Some(matched) = pick_lowest_remaining(&family_buckets) {
            return Some(matched);
        }
    }
    pick_lowest_remaining(candidates)
}

fn push_raw_bucket_tag(spans: &mut Vec<OutputSpan>, bucket_key: &str) {
    let clean_key = sanitize_span_text(bucket_key);
    spans.push(OutputSpan::label(format!("{clean_key}: ")));
}

fn push_humanized_bucket_tag(
    spans: &mut Vec<OutputSpan>,
    bucket: NormalizedBucket<'_>,
    include_window: bool,
) {
    if let Some((family, win)) = parse_known_bucket(bucket) {
        if include_window {
            spans.push(OutputSpan::label(format!("{family} {}", win.short_label())));
        } else {
            spans.push(OutputSpan::label(family));
        }
        spans.push(OutputSpan::normal(" "));
    } else {
        push_raw_bucket_tag(spans, bucket.key);
    }
}

fn push_bucket_tag(
    spans: &mut Vec<OutputSpan>,
    bucket: NormalizedBucket<'_>,
    selection: &str,
    window: &str,
    show_bucket_name: &str,
) {
    match show_bucket_name {
        "never" => {}
        "raw" => push_raw_bucket_tag(spans, bucket.key),
        "human" => push_humanized_bucket_tag(spans, bucket, true),
        _ if selection == "all" => push_humanized_bucket_tag(spans, bucket, window == "any"),
        _ => {}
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

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f155}")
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

        if should_hide(&instance.hide_when, signals, eval.clone()) || no_data {
            return WidgetOutput::Hidden;
        }
        let Some(total) = total_usd else {
            return WidgetOutput::Hidden;
        };

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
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
        assert_eq!(split_out.plain_text(), "in:336.6k out:51.4k");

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
            "tok 388000"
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

        // active_model misses "missing-active" -> falls back to lowest non-disabled with tie-break "alpha-model" < "beta-model";
        // auto omits raw bucket key on single-bucket fallback and emits default "5h" outer label.
        let active_out = QuotaWidget.render(
            &ctx,
            &WidgetInstance::new(widget_ids::QUOTA),
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(active_out.plain_text(), "5h 40% (2h)");
        assert_eq!(active_out.as_segment().unwrap().severity, Severity::Normal);

        // specific case-insensitive match on disabled bucket -> Critical with suffixless "quota" default label
        let mut spec_inst = WidgetInstance::new(widget_ids::QUOTA);
        spec_inst
            .options
            .insert("selection".to_owned(), json!("specific"));
        spec_inst
            .options
            .insert("bucket".to_owned(), json!("EXHAUSTED-MODEL"));
        let spec_out = QuotaWidget.render(&ctx, &spec_inst, &globals, RenderEvalOptions::default());
        assert_eq!(spec_out.plain_text(), "quota 0% (disabled, 10m)");
        assert_eq!(spec_out.as_segment().unwrap().severity, Severity::Critical);

        // all mode capped by max_buckets=2 under default window "5h"
        let mut all_inst = WidgetInstance::new(widget_ids::QUOTA);
        all_inst
            .options
            .insert("selection".to_owned(), json!("all"));
        all_inst.options.insert("max_buckets".to_owned(), json!(2));
        all_inst
            .options
            .insert("show_reset".to_owned(), json!(false));
        let all_out = QuotaWidget.render(&ctx, &all_inst, &globals, RenderEvalOptions::default());
        assert_eq!(
            all_out.plain_text(),
            "5h alpha-model: 40% | beta-model: 40%"
        );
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
            "T in:336.6k out:51.4k"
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
            "in:336.6k out:51.4k"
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
            "388k"
        );

        // quota omits raw bucket key on single-bucket auto fallback, emits default "5h" label, and honors overrides.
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
            "5h 42%"
        );
        assert_eq!(
            QuotaWidget
                .render(
                    &fallback_ctx,
                    &quota_default.clone().with_label("lim"),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "lim 42%"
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

        // show_bucket_name = "always" (legacy alias for "raw") keeps the bucket key even with an explicit label.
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

    fn live_antigravity_quota_map() -> BTreeMap<String, QuotaBucketPayload> {
        let mut quota = BTreeMap::new();
        quota.insert(
            "3p-5h".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(1.0),
                ..QuotaBucketPayload::default()
            },
        );
        quota.insert(
            "3p-weekly".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(1.0),
                ..QuotaBucketPayload::default()
            },
        );
        quota.insert(
            "gemini-5h".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.794),
                reset_in_seconds: Some(0),
                ..QuotaBucketPayload::default()
            },
        );
        quota.insert(
            "gemini-weekly".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.757),
                reset_in_seconds: Some(44_580),
                ..QuotaBucketPayload::default()
            },
        );
        quota
    }

    #[test]
    fn quota_window_classification_filtering_and_family_matching() {
        assert_eq!(
            classify_bucket_window("gemini-5h"),
            Some(QuotaWindow::FiveHour)
        );
        assert_eq!(
            classify_bucket_window("GEMINI-5H"),
            Some(QuotaWindow::FiveHour)
        );
        assert_eq!(
            classify_bucket_window("3p-weekly"),
            Some(QuotaWindow::Weekly)
        );
        assert_eq!(classify_bucket_window("3P-7D"), Some(QuotaWindow::Weekly));
        assert_eq!(classify_bucket_window("claude-opus-4-1"), None);

        assert_eq!(
            parse_known_bucket_key("3p-5h"),
            Some(("3P", QuotaWindow::FiveHour))
        );
        assert_eq!(
            parse_known_bucket_key("GEMINI-7D"),
            Some(("Gemini", QuotaWindow::Weekly))
        );
        assert_eq!(parse_known_bucket_key("enterprise-5h"), None);

        let globals = GlobalConfig::default();

        // Gemini active model selects gemini-5h by default, gemini-weekly under window=weekly,
        // and tightest gemini bucket (gemini-weekly at 75.7%) under window=any.
        let gemini_ctx = RenderContext::new(
            StdinPayload {
                model: Some(ModelPayload {
                    id: Some("Gemini 4 Hydrogen (Low)".to_owned()),
                    ..ModelPayload::default()
                }),
                quota: live_antigravity_quota_map(),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        assert_eq!(
            QuotaWidget
                .render(
                    &gemini_ctx,
                    &WidgetInstance::new(widget_ids::QUOTA),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "5h 79.4% (0s)"
        );

        let mut weekly_inst = WidgetInstance::new(widget_ids::QUOTA);
        weekly_inst
            .options
            .insert("window".to_owned(), json!("weekly"));
        assert_eq!(
            QuotaWidget
                .render(
                    &gemini_ctx,
                    &weekly_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "7d 75.7% (12h23m)"
        );

        let mut any_inst = WidgetInstance::new(widget_ids::QUOTA);
        any_inst.options.insert("window".to_owned(), json!("any"));
        assert_eq!(
            QuotaWidget
                .render(
                    &gemini_ctx,
                    &any_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "quota 75.7% (12h23m)"
        );

        // display_name fallback classifies Gemini when model.id is omitted/blank.
        let display_only_ctx = RenderContext::new(
            StdinPayload {
                model: Some(ModelPayload {
                    id: Some("   ".to_owned()),
                    display_name: Some("Gemini 2.5 Pro".to_owned()),
                    ..ModelPayload::default()
                }),
                quota: live_antigravity_quota_map(),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        assert_eq!(
            QuotaWidget
                .render(
                    &display_only_ctx,
                    &WidgetInstance::new(widget_ids::QUOTA),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "5h 79.4% (0s)"
        );

        // Non-Gemini model maps to 3p-* family.
        let claude_ctx = RenderContext::new(
            StdinPayload {
                model: Some(ModelPayload {
                    id: Some("claude-opus-4-1".to_owned()),
                    ..ModelPayload::default()
                }),
                quota: live_antigravity_quota_map(),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        assert_eq!(
            QuotaWidget
                .render(
                    &claude_ctx,
                    &WidgetInstance::new(widget_ids::QUOTA),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "5h 100%"
        );

        // Absent model metadata falls back to lowest remaining in window ("gemini-5h" at 79.4%),
        // with no raw bucket key leaked under default show_bucket_name: "auto".
        let no_model_ctx = RenderContext::new(
            StdinPayload {
                quota: live_antigravity_quota_map(),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        assert_eq!(
            QuotaWidget
                .render(
                    &no_model_ctx,
                    &WidgetInstance::new(widget_ids::QUOTA),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "5h 79.4% (0s)"
        );

        // Windowed payload missing requested window returns Hidden (no_data) instead of mislabeling.
        let mut weekly_only = BTreeMap::new();
        weekly_only.insert(
            "gemini-weekly".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.757),
                reset_in_seconds: Some(44_580),
                ..QuotaBucketPayload::default()
            },
        );
        let weekly_only_ctx = RenderContext::new(
            StdinPayload {
                model: Some(ModelPayload {
                    id: Some("Gemini 4".to_owned()),
                    ..ModelPayload::default()
                }),
                quota: weekly_only,
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        assert!(
            QuotaWidget
                .render(
                    &weekly_only_ctx,
                    &WidgetInstance::new(widget_ids::QUOTA),
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );

        // selection: "specific" bypasses window filtering.
        let mut specific_weekly = WidgetInstance::new(widget_ids::QUOTA);
        specific_weekly
            .options
            .insert("selection".to_owned(), json!("specific"));
        specific_weekly
            .options
            .insert("bucket".to_owned(), json!("GEMINI-WEEKLY"));
        assert_eq!(
            QuotaWidget
                .render(
                    &weekly_only_ctx,
                    &specific_weekly,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "7d 75.7% (12h23m)"
        );
    }

    #[test]
    fn quota_default_label_matrix_and_show_bucket_name_modes() {
        // default_label matrix
        for (selection, window, bucket, expected) in [
            ("active_model", "5h", None, "5h"),
            ("active_model", "weekly", None, "7d"),
            ("active_model", "any", None, "quota"),
            ("lowest_remaining", "5h", None, "5h"),
            ("lowest_remaining", "weekly", None, "7d"),
            ("lowest_remaining", "any", None, "quota"),
            ("all", "5h", None, "5h"),
            ("all", "weekly", None, "7d"),
            ("all", "any", None, ""),
            ("specific", "5h", Some("gemini-5h"), "5h"),
            ("specific", "5h", Some("3P-WEEKLY"), "7d"),
            ("specific", "weekly", Some("3p-7d"), "7d"),
            ("specific", "5h", Some("claude-opus-4-1"), "quota"),
            ("specific", "5h", None, "quota"),
        ] {
            let mut inst = WidgetInstance::new(widget_ids::QUOTA);
            inst.options
                .insert("selection".to_owned(), json!(selection));
            inst.options.insert("window".to_owned(), json!(window));
            if let Some(b) = bucket {
                inst.options.insert("bucket".to_owned(), json!(b));
            }
            assert_eq!(
                QuotaWidget.default_label(&inst),
                expected,
                "selection={selection} window={window} bucket={bucket:?}"
            );
        }

        let globals = GlobalConfig::default();
        let ctx = RenderContext::new(
            StdinPayload {
                model: Some(ModelPayload {
                    id: Some("Gemini 4 Hydrogen (Low)".to_owned()),
                    ..ModelPayload::default()
                }),
                quota: live_antigravity_quota_map(),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );

        // Single-mention "all" mode across windows under default show_bucket_name: "auto"
        let mut all_5h = WidgetInstance::new(widget_ids::QUOTA);
        all_5h.options.insert("selection".to_owned(), json!("all"));
        assert_eq!(
            QuotaWidget
                .render(&ctx, &all_5h, &globals, RenderEvalOptions::default())
                .plain_text(),
            "5h 3P 100% | Gemini 79.4% (0s)"
        );

        let mut all_weekly = all_5h.clone();
        all_weekly
            .options
            .insert("window".to_owned(), json!("weekly"));
        assert_eq!(
            QuotaWidget
                .render(&ctx, &all_weekly, &globals, RenderEvalOptions::default())
                .plain_text(),
            "7d 3P 100% | Gemini 75.7% (12h23m)"
        );

        let mut all_any = all_5h.clone();
        all_any.options.insert("window".to_owned(), json!("any"));
        assert_eq!(
            QuotaWidget
                .render(&ctx, &all_any, &globals, RenderEvalOptions::default())
                .plain_text(),
            "3P 5h 100% | 3P 7d 100% | Gemini 5h 79.4% (0s)"
        );

        // show_bucket_name modes on single-bucket active_model
        let mut human_single = WidgetInstance::new(widget_ids::QUOTA);
        human_single
            .options
            .insert("show_bucket_name".to_owned(), json!("human"));
        assert_eq!(
            QuotaWidget
                .render(&ctx, &human_single, &globals, RenderEvalOptions::default())
                .plain_text(),
            "5h Gemini 5h 79.4% (0s)"
        );

        let mut raw_single = WidgetInstance::new(widget_ids::QUOTA);
        raw_single
            .options
            .insert("show_bucket_name".to_owned(), json!("raw"));
        assert_eq!(
            QuotaWidget
                .render(&ctx, &raw_single, &globals, RenderEvalOptions::default())
                .plain_text(),
            "5h gemini-5h: 79.4% (0s)"
        );

        let mut always_single = WidgetInstance::new(widget_ids::QUOTA);
        always_single
            .options
            .insert("show_bucket_name".to_owned(), json!("always"));
        assert_eq!(
            QuotaWidget
                .render(&ctx, &always_single, &globals, RenderEvalOptions::default())
                .plain_text(),
            "5h gemini-5h: 79.4% (0s)"
        );

        // show_bucket_name: "never" suppresses tags in "all" mode too
        let mut all_never = all_5h.clone();
        all_never
            .options
            .insert("show_bucket_name".to_owned(), json!("never"));
        assert_eq!(
            QuotaWidget
                .render(&ctx, &all_never, &globals, RenderEvalOptions::default())
                .plain_text(),
            "5h 100% | 79.4% (0s)"
        );

        // Unrecognized windowed key (e.g. "enterprise-5h") degrades cleanly to sanitized raw key tag
        let mut unknown_quota = live_antigravity_quota_map();
        unknown_quota.insert(
            "enterprise-5h".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.5),
                ..QuotaBucketPayload::default()
            },
        );
        let unknown_ctx = RenderContext::new(
            StdinPayload {
                quota: unknown_quota,
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        let mut all_unknown = all_5h.clone();
        all_unknown
            .options
            .insert("max_buckets".to_owned(), json!(4));
        assert_eq!(
            QuotaWidget
                .render(
                    &unknown_ctx,
                    &all_unknown,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "5h 3P 100% | enterprise-5h: 50% | Gemini 79.4% (0s)"
        );

        // Descriptor exposes window option and 4 show_bucket_name variants
        let desc = QuotaWidget.descriptor();
        assert!(desc.options.iter().any(|o| o.key == "window"));
        let bucket_name_opt = desc
            .options
            .iter()
            .find(|o| o.key == "show_bucket_name")
            .unwrap();
        if let OptionKind::Enum { variants } = bucket_name_opt.kind {
            let values: Vec<&str> = variants.iter().map(|v| v.value).collect();
            assert_eq!(values, vec!["auto", "human", "raw", "never"]);
        } else {
            panic!("expected show_bucket_name to be Enum");
        }
    }

    #[test]
    fn quota_broadened_window_tokens_metadata_guard_and_gemini_lineup() {
        // 1. Delimiters (-, _, /, :, space), window token variants, and bare keys
        for (key, expected) in [
            ("gemini-5h", Some(QuotaWindow::FiveHour)),
            ("gemini_5hr", Some(QuotaWindow::FiveHour)),
            ("gemini/5hour", Some(QuotaWindow::FiveHour)),
            ("3p:5H", Some(QuotaWindow::FiveHour)),
            ("3p 5HR", Some(QuotaWindow::FiveHour)),
            ("5h", Some(QuotaWindow::FiveHour)),
            ("5HOUR", Some(QuotaWindow::FiveHour)),
            ("gemini-weekly", Some(QuotaWindow::Weekly)),
            ("gemini_7d", Some(QuotaWindow::Weekly)),
            ("3p/week", Some(QuotaWindow::Weekly)),
            ("3p:WEEKLY", Some(QuotaWindow::Weekly)),
            ("3p week", Some(QuotaWindow::Weekly)),
            ("weekly", Some(QuotaWindow::Weekly)),
            ("7d", Some(QuotaWindow::Weekly)),
            ("week", Some(QuotaWindow::Weekly)),
            ("claude-opus-4-1", None),
        ] {
            assert_eq!(classify_bucket_window(key), expected, "key={key}");
        }

        // Known family+window parsing across non-hyphenated delimiters
        assert_eq!(
            parse_known_bucket_key("gemini_5hr"),
            Some(("Gemini", QuotaWindow::FiveHour))
        );
        assert_eq!(
            parse_known_bucket_key("3p/weekly"),
            Some(("3P", QuotaWindow::Weekly))
        );
        assert_eq!(
            parse_known_bucket_key("gemini:7d"),
            Some(("Gemini", QuotaWindow::Weekly))
        );
        assert_eq!(
            parse_known_bucket_key("3p week"),
            Some(("3P", QuotaWindow::Weekly))
        );

        let globals = GlobalConfig::default();

        // 2. Metadata-tagged buckets (extra: window / period / interval) + humanized tags
        let mut metadata_quota = BTreeMap::new();
        let mut gemini_extra = BTreeMap::new();
        gemini_extra.insert("window".to_owned(), json!("5hr"));
        metadata_quota.insert(
            "gemini".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.82),
                reset_in_seconds: Some(7_200),
                extra: gemini_extra,
                ..QuotaBucketPayload::default()
            },
        );
        let mut third_party_extra = BTreeMap::new();
        third_party_extra.insert("period".to_owned(), json!("7d"));
        metadata_quota.insert(
            "3p".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.64),
                reset_in_seconds: Some(86_400),
                extra: third_party_extra,
                ..QuotaBucketPayload::default()
            },
        );
        let mut interval_extra = BTreeMap::new();
        interval_extra.insert("interval".to_owned(), json!("5hour"));
        metadata_quota.insert(
            "3p_alt".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.95),
                reset_in_seconds: None,
                extra: interval_extra,
                ..QuotaBucketPayload::default()
            },
        );

        let meta_ctx = RenderContext::new(
            StdinPayload {
                model: Some(ModelPayload {
                    id: Some("neon-pro".to_owned()),
                    ..ModelPayload::default()
                }),
                quota: metadata_quota,
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );

        assert_eq!(
            QuotaWidget
                .render(
                    &meta_ctx,
                    &WidgetInstance::new(widget_ids::QUOTA),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "5h 82% (2h)"
        );

        let mut meta_all_any = WidgetInstance::new(widget_ids::QUOTA);
        meta_all_any
            .options
            .insert("selection".to_owned(), json!("all"));
        meta_all_any
            .options
            .insert("window".to_owned(), json!("any"));
        assert_eq!(
            QuotaWidget
                .render(
                    &meta_ctx,
                    &meta_all_any,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "3P 7d 64% (1d) | 3p_alt: 95% | Gemini 5h 82% (2h)"
        );

        // 3. Gemini lineup markers (gemini, neon, carbon, helium, hydrogen) vs 3P across delimiters
        let mut delimited_quota = BTreeMap::new();
        delimited_quota.insert(
            "gemini_5h".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.71),
                reset_in_seconds: Some(3_600),
                ..QuotaBucketPayload::default()
            },
        );
        delimited_quota.insert(
            "3p/5h".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.99),
                reset_in_seconds: None,
                ..QuotaBucketPayload::default()
            },
        );
        for (model_id, display_name, expected) in [
            (Some("Gemini 4"), None, "5h 71% (1h)"),
            (Some("neon-fast"), None, "5h 71% (1h)"),
            (Some("Carbon-Medium"), None, "5h 71% (1h)"),
            (None, Some("Helium Preview"), "5h 71% (1h)"),
            (Some("hydrogen-low"), None, "5h 71% (1h)"),
            (Some("claude-sonnet-4"), None, "5h 99%"),
        ] {
            let ctx = RenderContext::new(
                StdinPayload {
                    model: Some(ModelPayload {
                        id: model_id.map(str::to_owned),
                        display_name: display_name.map(str::to_owned),
                        ..ModelPayload::default()
                    }),
                    quota: delimited_quota.clone(),
                    ..StdinPayload::default()
                },
                PayloadDecodeStatus::Valid,
                0,
            );
            assert_eq!(
                QuotaWidget
                    .render(
                        &ctx,
                        &WidgetInstance::new(widget_ids::QUOTA),
                        &globals,
                        RenderEvalOptions::default()
                    )
                    .plain_text(),
                expected,
                "model_id={model_id:?} display_name={display_name:?}"
            );
        }

        // 4. FIVE_HOUR_MAX_RESET_SECS (18_000) guard on windowed and windowless payloads
        // Windowed bucket labeled "-5h" with reset > 18_000s is rejected under window: "5h"
        let mut over_5h_windowed = BTreeMap::new();
        over_5h_windowed.insert(
            "gemini-5h".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.5),
                reset_in_seconds: Some(18_001),
                ..QuotaBucketPayload::default()
            },
        );
        let over_5h_ctx = RenderContext::new(
            StdinPayload {
                quota: over_5h_windowed,
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        assert!(
            QuotaWidget
                .render(
                    &over_5h_ctx,
                    &WidgetInstance::new(widget_ids::QUOTA),
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );

        // Exact 18_000s boundary is retained under window: "5h"
        let mut exact_5h_quota = BTreeMap::new();
        exact_5h_quota.insert(
            "gemini_5h".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.55),
                reset_in_seconds: Some(18_000),
                ..QuotaBucketPayload::default()
            },
        );
        let exact_5h_ctx = RenderContext::new(
            StdinPayload {
                quota: exact_5h_quota,
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        assert_eq!(
            QuotaWidget
                .render(
                    &exact_5h_ctx,
                    &WidgetInstance::new(widget_ids::QUOTA),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "5h 55% (5h)"
        );

        // Windowless payload with > 18_000s bucket is excluded from "5h" and preferred under "weekly"
        let mut windowless_mixed = BTreeMap::new();
        windowless_mixed.insert(
            "alpha".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.80),
                reset_in_seconds: Some(14_400),
                ..QuotaBucketPayload::default()
            },
        );
        windowless_mixed.insert(
            "beta".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.25),
                reset_in_seconds: Some(432_000),
                ..QuotaBucketPayload::default()
            },
        );
        let windowless_ctx = RenderContext::new(
            StdinPayload {
                quota: windowless_mixed,
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        assert_eq!(
            QuotaWidget
                .render(
                    &windowless_ctx,
                    &WidgetInstance::new(widget_ids::QUOTA),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "5h 80% (4h)"
        );
        let mut weekly_inst = WidgetInstance::new(widget_ids::QUOTA);
        weekly_inst
            .options
            .insert("window".to_owned(), json!("weekly"));
        assert_eq!(
            QuotaWidget
                .render(
                    &windowless_ctx,
                    &weekly_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "7d 25% (5d)"
        );

        // Windowless payload with only > 18_000s bucket hides under "5h", shows under "weekly" & "specific"
        let mut windowless_weekly_only = BTreeMap::new();
        windowless_weekly_only.insert(
            "beta".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.25),
                reset_in_seconds: Some(432_000),
                ..QuotaBucketPayload::default()
            },
        );
        let windowless_weekly_ctx = RenderContext::new(
            StdinPayload {
                quota: windowless_weekly_only,
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        assert!(
            QuotaWidget
                .render(
                    &windowless_weekly_ctx,
                    &WidgetInstance::new(widget_ids::QUOTA),
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );
        assert_eq!(
            QuotaWidget
                .render(
                    &windowless_weekly_ctx,
                    &weekly_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "7d 25% (5d)"
        );
        let mut specific_beta = WidgetInstance::new(widget_ids::QUOTA);
        specific_beta
            .options
            .insert("selection".to_owned(), json!("specific"));
        specific_beta
            .options
            .insert("bucket".to_owned(), json!("beta"));
        assert_eq!(
            QuotaWidget
                .render(
                    &windowless_weekly_ctx,
                    &specific_beta,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "quota 25% (5d)"
        );

        // Legacy windowless <= 18_000s fallback still shows under "weekly" when no > 18_000s exists
        let mut legacy_short = BTreeMap::new();
        legacy_short.insert(
            "legacy".to_owned(),
            QuotaBucketPayload {
                remaining_fraction: Some(0.45),
                reset_in_seconds: Some(16_200),
                ..QuotaBucketPayload::default()
            },
        );
        let legacy_ctx = RenderContext::new(
            StdinPayload {
                quota: legacy_short,
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            0,
        );
        assert_eq!(
            QuotaWidget
                .render(
                    &legacy_ctx,
                    &weekly_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "7d 45% (4h30m)"
        );
    }
}
