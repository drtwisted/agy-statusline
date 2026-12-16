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
use crate::widgets::contract::OutputSpan;
pub use crate::widgets::contract::push_label_prefix;
use crate::widgets::options::OptionBag;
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

/// Appends an optional [`OutputSpan::icon`] + `" "` spacer when not in raw/minimalist mode.
pub(crate) fn push_icon_prefix(spans: &mut Vec<OutputSpan>, bag: OptionBag<'_>, raw_mode: bool) {
    if raw_mode {
        return;
    }
    if let Some(icon) = clean_non_empty(bag.get_non_empty_str("icon")) {
        spans.push(OutputSpan::icon(icon));
        spans.push(OutputSpan::normal(" "));
    }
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
