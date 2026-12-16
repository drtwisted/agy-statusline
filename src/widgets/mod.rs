//! Widget contract, option schemas, conditional hide rules, formatting, registry, and mocks (Wave 5).

pub mod catalog;
pub mod contract;
pub mod format;
pub mod hide;
pub mod mocks;
pub mod options;
pub mod registry;

pub use contract::{
    OutputSpan, RenderEvalOptions, RenderedSegment, Severity, SpanRole, Widget, WidgetCapabilities,
    WidgetCategory, WidgetDescriptor, WidgetOutput, effective_raw, push_label_prefix,
    resolve_widget_label,
};
pub use format::{
    MAX_FORMAT_DECIMALS, effective_number_format, format_bytes_iec, format_currency_usd,
    format_duration_secs, format_f64, format_percent, format_u64, sanitize_hyperlink_url,
};
pub use hide::{HideSignals, should_hide};
pub use mocks::{MOCK_NOW_EPOCH_MS, MockScenario, ParseMockScenarioError};
pub use options::{
    EnumVariant, ICON_OPTION, OptionBag, OptionDefault, OptionDescriptor, OptionKind,
};
pub use registry::{RegistryError, WidgetRegistry};
