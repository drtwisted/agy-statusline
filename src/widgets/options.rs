//! Declarative widget option metadata and panic-free `OptionBag` reader.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::config::{ColorSpec, WidgetInstance};

/// Single selectable choice for [`OptionKind::Enum`] or [`OptionKind::MultiSelect`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnumVariant {
    /// Canonical option value stored in `WidgetInstance.options`.
    pub value: &'static str,
    /// Human-readable label shown in the TUI property inspector.
    pub label: &'static str,
    /// Concise help text describing this variant.
    pub description: &'static str,
}

/// Typed schema definition for a single widget option control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionKind {
    /// Boolean toggle switch.
    Bool,
    /// Single-choice enumeration from fixed [`EnumVariant`] entries.
    Enum {
        /// Allowed variant values.
        variants: &'static [EnumVariant],
    },
    /// Ordered multi-choice subset from fixed [`EnumVariant`] entries.
    MultiSelect {
        /// Allowed variant values.
        variants: &'static [EnumVariant],
    },
    /// Bounded integer option.
    Int {
        /// Minimum inclusive bound.
        min: i64,
        /// Maximum inclusive bound.
        max: i64,
        /// Suggested UI step increment.
        step: i64,
    },
    /// Freeform UTF-8 text field.
    Text {
        /// UI placeholder hint.
        placeholder: &'static str,
        /// Optional maximum character/byte length hint.
        max_len: Option<usize>,
    },
    /// Icon or symbol glyph field with optional quick-pick presets.
    Glyph {
        /// Suggested glyph preset strings.
        presets: &'static [&'static str],
    },
    /// Terminal color value compatible with [`ColorSpec`].
    Color,
}

/// Static, const-constructible default value for an [`OptionDescriptor`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionDefault {
    /// Option is unset (`None`) by default.
    None,
    /// Boolean default.
    Bool(bool),
    /// Signed integer default.
    Int(i64),
    /// Static string default.
    Text(&'static str),
    /// Static list of string defaults (for [`OptionKind::MultiSelect`]).
    TextList(&'static [&'static str]),
    /// Static [`ColorSpec`] default.
    Color(ColorSpec),
}

impl OptionDefault {
    /// Converts this static default to a [`serde_json::Value`] for generic UI/config serialization.
    #[must_use]
    pub fn to_json(self) -> Value {
        match self {
            Self::None => Value::Null,
            Self::Bool(flag) => Value::Bool(flag),
            Self::Int(num) => json!(num),
            Self::Text(text) => Value::String(text.to_owned()),
            Self::TextList(items) => json!(items),
            Self::Color(color) => serde_json::to_value(color).unwrap_or(Value::Null),
        }
    }

    /// Converts this static default to `Some(Value)`, or `None` for [`OptionDefault::None`].
    #[must_use]
    pub fn to_optional_json(self) -> Option<Value> {
        match self {
            Self::None => None,
            other => Some(other.to_json()),
        }
    }
}

/// Static declarative metadata describing one configurable widget option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionDescriptor {
    /// Key stored inside `WidgetInstance.options`.
    pub key: &'static str,
    /// Human-readable field label shown in the TUI inspector.
    pub label: &'static str,
    /// Concise help text explaining the option's effect.
    pub description: &'static str,
    /// Control kind, choices, and bounds.
    pub kind: OptionKind,
    /// Default value applied when omitted or invalid.
    pub default: OptionDefault,
}

/// Reusable `"icon"` [`OptionDescriptor`] shared across widgets supporting an icon prefix.
pub const ICON_OPTION: OptionDescriptor = OptionDescriptor {
    key: "icon",
    label: "Icon",
    description: "Optional glyph or icon prefix rendered before the widget value.",
    kind: OptionKind::Glyph {
        presets: &[
            "", "●", "◆", "▸", "⚡", "📁", "🌿", "🤖", "⏱", "\u{f135}", "\u{f07b}", "\u{e0a0}",
            "\u{f2db}", "\u{f200}", "\u{f1c0}", "\u{f252}", "\u{f155}", "\u{f017}", "\u{f071}",
            "\u{f0e7}", "\u{f0c1}",
        ],
    },
    default: OptionDefault::None,
};

/// Tolerant, panic-free reader over `WidgetInstance.options`.
#[derive(Debug, Clone, Copy)]
pub struct OptionBag<'a> {
    options: &'a BTreeMap<String, Value>,
}

impl<'a> OptionBag<'a> {
    /// Creates an [`OptionBag`] reading directly from `options`.
    #[must_use]
    pub const fn new(options: &'a BTreeMap<String, Value>) -> Self {
        Self { options }
    }

    /// Creates an [`OptionBag`] borrowing `instance.options`.
    #[must_use]
    pub const fn from_instance(instance: &'a WidgetInstance) -> Self {
        Self::new(&instance.options)
    }

    /// Returns `true` if `key` is present in the underlying map.
    #[must_use]
    pub fn contains_key(&self, key: &str) -> bool {
        self.options.contains_key(key)
    }

    /// Reads a boolean option, falling back to `default` if absent or non-boolean.
    #[must_use]
    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        self.options
            .get(key)
            .and_then(Value::as_bool)
            .unwrap_or(default)
    }

    /// Reads the first key in `keys` that holds a JSON boolean, else `default`.
    #[must_use]
    pub fn get_bool_any(&self, keys: &[&str], default: bool) -> bool {
        for key in keys {
            if let Some(flag) = self.options.get(*key).and_then(Value::as_bool) {
                return flag;
            }
        }
        default
    }

    /// Reads a bounded integer option, falling back to `default` when missing, non-integer,
    /// or outside `min..=max`.
    #[must_use]
    pub fn get_int(&self, key: &str, min: i64, max: i64, default: i64) -> i64 {
        if min > max {
            return default;
        }
        match self.options.get(key).and_then(Value::as_i64) {
            Some(value) if (min..=max).contains(&value) => value,
            _ => default,
        }
    }

    /// Reads an optional string slice without trimming.
    #[must_use]
    pub fn get_optional_str(&self, key: &str) -> Option<&'a str> {
        self.options.get(key).and_then(Value::as_str)
    }

    /// Reads a string option, falling back to `default` if absent or non-string.
    #[must_use]
    pub fn get_str(&self, key: &str, default: &'a str) -> &'a str {
        self.get_optional_str(key).unwrap_or(default)
    }

    /// Reads a non-empty, non-whitespace-only string option.
    #[must_use]
    pub fn get_non_empty_str(&self, key: &str) -> Option<&'a str> {
        self.get_optional_str(key)
            .filter(|text| !text.trim().is_empty())
    }

    /// Reads an enum option matching any entry in `allowed` (case-insensitive ASCII),
    /// returning the canonical entry from `allowed` or falling back to `default`.
    #[must_use]
    pub fn get_enum<'b>(&self, key: &str, allowed: &[&'b str], default: &'b str) -> &'b str {
        let Some(raw) = self.get_optional_str(key) else {
            return default;
        };
        let trimmed = raw.trim();
        for &candidate in allowed {
            if trimmed.eq_ignore_ascii_case(candidate) {
                return candidate;
            }
        }
        default
    }

    /// Reads a multi-select string array, filtering to `allowed` (preserving order and
    /// deduplicating), or falling back to `default` when missing, non-array, or wholly invalid.
    #[must_use]
    pub fn get_multi_select(&self, key: &str, allowed: &[&str], default: &[&str]) -> Vec<String> {
        let Some(Value::Array(items)) = self.options.get(key) else {
            return default.iter().map(|s| (*s).to_owned()).collect();
        };

        if items.is_empty() {
            return Vec::new();
        }

        let mut selected = Vec::new();
        for item in items {
            let Some(raw) = item.as_str() else {
                continue;
            };
            let trimmed = raw.trim();
            if let Some(&canonical) = allowed
                .iter()
                .find(|candidate| trimmed.eq_ignore_ascii_case(candidate))
                && !selected.iter().any(|existing| existing == canonical)
            {
                selected.push(canonical.to_owned());
            }
        }

        if selected.is_empty() {
            default.iter().map(|s| (*s).to_owned()).collect()
        } else {
            selected
        }
    }

    /// Reads a [`ColorSpec`] option, returning `None` if absent or malformed.
    #[must_use]
    pub fn get_color(&self, key: &str) -> Option<ColorSpec> {
        let value = self.options.get(key)?;
        serde_json::from_value::<ColorSpec>(value.clone()).ok()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::config::BasicColor;

    #[test]
    fn option_default_converts_cleanly_to_json() {
        assert_eq!(OptionDefault::None.to_json(), Value::Null);
        assert_eq!(OptionDefault::None.to_optional_json(), None);
        assert_eq!(OptionDefault::Bool(true).to_json(), json!(true));
        assert_eq!(OptionDefault::Int(12).to_json(), json!(12));
        assert_eq!(OptionDefault::Text("compact").to_json(), json!("compact"));
        assert_eq!(
            OptionDefault::TextList(&["a", "b"]).to_json(),
            json!(["a", "b"])
        );
        assert_eq!(
            OptionDefault::Color(ColorSpec::Basic(BasicColor::BrightCyan)).to_json(),
            json!("bright_cyan")
        );
        assert_eq!(ICON_OPTION.key, "icon");
        assert_eq!(ICON_OPTION.default.to_optional_json(), None);
    }

    #[test]
    fn option_bag_falls_back_safely_on_mistyped_or_out_of_range_values() {
        let mut map = BTreeMap::new();
        map.insert("show_icon".to_owned(), json!("yes"));
        map.insert("width".to_owned(), json!(999));
        map.insert("negative_width".to_owned(), json!(-5));
        map.insert("non_int".to_owned(), json!("twenty"));
        map.insert("mode".to_owned(), json!("UNKNOWN"));
        map.insert("valid_mode_case".to_owned(), json!(" CoMpAcT "));
        map.insert("blank_text".to_owned(), json!("   "));
        map.insert("bad_color".to_owned(), json!("#zzzzzz"));
        map.insert("good_color".to_owned(), json!("#1e1e2e"));
        map.insert("empty_array".to_owned(), json!([]));
        map.insert(
            "bad_multi".to_owned(),
            json!(["nope", 123, "still_invalid"]),
        );
        map.insert(
            "mixed_multi".to_owned(),
            json!(["STAGED", "invalid", "staged", "untracked"]),
        );
        map.insert("unrecognized_key".to_owned(), json!({ "nested": 1 }));
        map.insert("diff_stats".to_owned(), json!(false));

        let bag = OptionBag::new(&map);
        assert!(bag.contains_key("unrecognized_key"));
        assert!(bag.get_bool("show_icon", true));
        assert!(!bag.get_bool_any(&["show_diff_stats", "diff_stats"], true));
        assert_eq!(bag.get_int("width", 4, 40, 12), 12);
        assert_eq!(bag.get_int("negative_width", 1, 10, 5), 5);
        assert_eq!(bag.get_int("non_int", 1, 10, 5), 5);
        assert_eq!(bag.get_int("width", 10, 5, 7), 7);
        assert_eq!(
            bag.get_enum("mode", &["compact", "full"], "compact"),
            "compact"
        );
        assert_eq!(
            bag.get_enum("valid_mode_case", &["compact", "full"], "full"),
            "compact"
        );
        assert_eq!(bag.get_str("blank_text", "fallback"), "   ");
        assert_eq!(bag.get_non_empty_str("blank_text"), None);
        assert_eq!(bag.get_color("bad_color"), None);
        assert_eq!(
            bag.get_color("good_color"),
            Some(ColorSpec::Rgb {
                r: 0x1e,
                g: 0x1e,
                b: 0x2e,
            })
        );
        assert_eq!(
            bag.get_multi_select("empty_array", &["staged", "untracked"], &["staged"]),
            Vec::<String>::new()
        );
        assert_eq!(
            bag.get_multi_select("bad_multi", &["staged", "untracked"], &["staged"]),
            vec!["staged".to_owned()]
        );
        assert_eq!(
            bag.get_multi_select("mixed_multi", &["staged", "untracked"], &["staged"]),
            vec!["staged".to_owned(), "untracked".to_owned()]
        );
        assert_eq!(bag.get_str("missing", "default"), "default");
    }
}
