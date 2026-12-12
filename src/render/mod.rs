//! Multi-line ANSI layout engine, terminal width truncation, `--title` plain text, and hit spans (Wave 6).

pub mod color;
pub mod layout;
pub mod pipeline;
pub mod style;
pub mod width;

pub use color::{
    ANSI_RESET, ColorEnv, OSC8_CLOSE, ResolvedColorLevel, ansi256_to_rgb, detect_color_level,
    downsample_color, format_styled_text, resolve_color_level, rgb_to_ansi256, rgb_to_basic16,
    write_osc8_open, write_sgr_open,
};
pub use layout::{render_status_line, render_status_line_with_hooks};
pub use pipeline::{
    NoopPostProcessor, RenderOptions, RenderPostProcessor, RenderedLine, RenderedStatusLine,
    ResolvedSeparator, SeparatorRenderer, SeparatorSlotContext, StandardSeparatorRenderer,
    StyledRun, WidgetHitSpan,
};
pub use style::{
    EffectivePadding, InheritedColors, ResolvedStyle, effective_merge_mode,
    resolve_separator_style, resolve_slot_padding, resolve_span_style, resolve_widget_base_style,
    suppresses_separator,
};
pub use width::{
    TruncateResult, display_width, display_width_plain, grapheme_width, strip_ansi,
    truncate_to_width,
};
