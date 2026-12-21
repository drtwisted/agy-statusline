//! Built-in widget catalog grouped by domain.

pub mod agent;
pub mod budget;
pub mod env;
pub mod git;
pub mod layout;
pub mod model;
pub mod modes;
pub mod session;

use unicode_segmentation::UnicodeSegmentation;

use crate::config::WidgetInstance;
pub use crate::widgets::contract::push_label_prefix;
use crate::widgets::contract::{OutputSpan, RenderEvalOptions, Widget};
use crate::widgets::registry::WidgetRegistry;

/// Returns `true` when `instance` sets an explicit `label` or legacy string `options["label"]`.
pub(crate) fn has_explicit_label_override(instance: &WidgetInstance) -> bool {
    instance.label.is_some()
        || instance
            .options
            .get("label")
            .and_then(serde_json::Value::as_str)
            .is_some()
}

/// Registers all built-in catalog widgets into `registry`.
pub(crate) fn register_builtins(registry: &mut WidgetRegistry) {
    agent::register(registry);
    modes::register(registry);
    session::register(registry);
    env::register(registry);
    model::register(registry);
    budget::register(registry);
    git::register(registry);
    layout::register(registry);
}

/// Strips ASCII control characters (`0x00..=0x1F`, `0x7F`) from span text so widgets
/// never emit raw ANSI SGR or OSC 8 escape sequences.
pub(crate) fn sanitize_span_text(raw: &str) -> String {
    raw.chars().filter(|ch| !ch.is_ascii_control()).collect()
}

/// Returns a trimmed, control-stripped non-empty string if present and non-blank.
pub(crate) fn clean_non_empty(raw: Option<&str>) -> Option<String> {
    let text = raw?;
    let cleaned = sanitize_span_text(text);
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

/// Appends an [`OutputSpan::icon`] + `" "` spacer when not in raw/minimalist mode, returning
/// `true` when an icon prefix was emitted.
///
/// Precedence:
/// 1. `raw_mode == true` -> emits nothing (`false`).
/// 2. `instance.options["icon"]` is a JSON string:
///    - non-empty after control-byte stripping/trimming -> emits custom icon (`true`).
///    - empty or whitespace-only (`""`) -> explicit suppression (`false`).
/// 3. Omitted or non-string `options["icon"]`: if `eval.nerd_font`, emits
///    `widget.default_nerd_icon(instance)` when `Some` (`true`).
pub(crate) fn push_icon_prefix<W: Widget + ?Sized>(
    widget: &W,
    spans: &mut Vec<OutputSpan>,
    instance: &WidgetInstance,
    raw_mode: bool,
    eval: &RenderEvalOptions,
) -> bool {
    if raw_mode {
        return false;
    }
    if let Some(raw_icon) = instance
        .options
        .get("icon")
        .and_then(serde_json::Value::as_str)
    {
        if let Some(icon) = clean_non_empty(Some(raw_icon)) {
            spans.push(OutputSpan::icon(icon));
            spans.push(OutputSpan::normal(" "));
            return true;
        }
        return false;
    }
    if eval.nerd_font
        && let Some(icon) = clean_non_empty(widget.default_nerd_icon(instance))
    {
        spans.push(OutputSpan::icon(icon));
        spans.push(OutputSpan::normal(" "));
        return true;
    }
    false
}

/// Truncates `text` to at most `max_graphemes` grapheme clusters, appending `"..."` when shortened
/// (provided `max_graphemes > 3`).
pub(crate) fn truncate_graphemes_ellipsis(text: &str, max_graphemes: usize) -> String {
    if max_graphemes == 0 {
        return String::new();
    }
    let graphemes: Vec<&str> = text.graphemes(true).collect();
    if graphemes.len() <= max_graphemes {
        return text.to_owned();
    }
    if max_graphemes <= 3 {
        return graphemes[..max_graphemes].concat();
    }
    let keep = max_graphemes - 3;
    let mut out = graphemes[..keep].concat();
    out.push_str("...");
    out
}

/// Truncates `text` to at most `max_graphemes` grapheme clusters without adding an ellipsis.
pub(crate) fn take_graphemes(text: &str, max_graphemes: usize) -> String {
    text.graphemes(true).take(max_graphemes).collect()
}
