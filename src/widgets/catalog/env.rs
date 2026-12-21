//! Workspace path, terminal width, and host memory widgets (`A12`, `A13`, `D5`).

use unicode_segmentation::UnicodeSegmentation;

use crate::config::{GlobalConfig, HideCondition, WidgetInstance, widget_ids};
use crate::ingest::{DataDemand, RenderContext};
use crate::widgets::catalog::{clean_non_empty, push_icon_prefix, push_label_prefix};
use crate::widgets::contract::{
    OutputSpan, RenderEvalOptions, RenderedSegment, Severity, Widget, WidgetCapabilities,
    WidgetCategory, WidgetDescriptor, WidgetOutput, effective_raw,
};
use crate::widgets::format::{
    effective_number_format, format_bytes_iec, format_percent, format_u64,
};
use crate::widgets::hide::{HideSignals, should_hide};
use crate::widgets::options::{
    EnumVariant, ICON_OPTION, OptionBag, OptionDefault, OptionDescriptor, OptionKind,
};
use crate::widgets::registry::WidgetRegistry;

pub(crate) fn register(registry: &mut WidgetRegistry) {
    registry.register(CwdWidget).expect("cwd ID must be unique");
    registry
        .register(TerminalWidthWidget)
        .expect("terminal_width ID must be unique");
    registry
        .register(MemoryWidget)
        .expect("memory ID must be unique");
}

// ---------------------------------------------------------------------------
// cwd
// ---------------------------------------------------------------------------

static CWD_SOURCES: &[EnumVariant] = &[
    EnumVariant {
        value: "current",
        label: "Current Directory",
        description: "Use workspace.current_dir / cwd (falls back to project_dir).",
    },
    EnumVariant {
        value: "project",
        label: "Project Directory",
        description: "Prefer workspace.project_dir (falls back to effective cwd).",
    },
];

static CWD_STYLES: &[EnumVariant] = &[
    EnumVariant {
        value: "tilde",
        label: "Tilde (~)",
        description: "Replace the home directory prefix with '~'.",
    },
    EnumVariant {
        value: "fish",
        label: "Fish-style",
        description: "Replace home with '~' and shorten parent segments to one letter.",
    },
    EnumVariant {
        value: "basename",
        label: "Basename",
        description: "Show only the final directory segment.",
    },
    EnumVariant {
        value: "segments",
        label: "Last N Segments",
        description: "Keep up to max_segments trailing path segments.",
    },
    EnumVariant {
        value: "project_relative",
        label: "Project Relative",
        description: "Show path relative to workspace.project_dir (falls back to tilde).",
    },
];

static CWD_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "source",
        label: "Path Source",
        description: "Select current working directory or project root directory.",
        kind: OptionKind::Enum {
            variants: CWD_SOURCES,
        },
        default: OptionDefault::Text("current"),
    },
    OptionDescriptor {
        key: "style",
        label: "Path Style",
        description: "Abbreviation style applied to the directory path.",
        kind: OptionKind::Enum {
            variants: CWD_STYLES,
        },
        default: OptionDefault::Text("tilde"),
    },
    OptionDescriptor {
        key: "max_segments",
        label: "Max Segments",
        description: "Maximum trailing segments kept when style is 'segments'.",
        kind: OptionKind::Int {
            min: 1,
            max: 8,
            step: 1,
        },
        default: OptionDefault::Int(3),
    },
];

static CWD_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static CWD_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::CWD,
    display_name: "Working Directory",
    description: "Displays the current or project directory with configurable path abbreviation.",
    category: WidgetCategory::WorkspaceHost,
    keywords: &["cwd", "pwd", "directory", "path", "folder", "workspace"],
    options: CWD_OPTIONS,
    supported_hide_conditions: CWD_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        ..WidgetCapabilities::NONE
    },
};

/// Current or project working directory widget (`A12`).
pub struct CwdWidget;

impl Widget for CwdWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &CWD_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f07b}")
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
        let source = bag.get_enum("source", &["current", "project"], "current");
        let style = bag.get_enum(
            "style",
            &["tilde", "fish", "basename", "segments", "project_relative"],
            "tilde",
        );
        let max_segments = usize::try_from(bag.get_int("max_segments", 1, 8, 3)).unwrap_or(3);

        let raw_path = if source == "project" {
            clean_non_empty(
                ctx.payload
                    .workspace
                    .as_ref()
                    .and_then(|ws| ws.project_dir.as_deref()),
            )
            .or_else(|| clean_non_empty(ctx.effective_cwd()))
        } else {
            clean_non_empty(ctx.effective_cwd())
        };

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = raw_path.is_none();
        signals.is_empty = raw_path.is_none();

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(path) = raw_path else {
            return WidgetOutput::Hidden;
        };

        let norm_path = normalize_path(&path);
        let home_norm = resolve_home_dir(&eval).map(|h| normalize_path(&h));
        let project_norm = clean_non_empty(
            ctx.payload
                .workspace
                .as_ref()
                .and_then(|ws| ws.project_dir.as_deref()),
        )
        .map(|p| normalize_path(&p));

        let formatted = format_cwd_path(
            &norm_path,
            home_norm.as_deref(),
            project_norm.as_deref(),
            style,
            max_segments,
        );

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);
        spans.push(OutputSpan::value(formatted));
        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(Severity::Normal))
    }
}

fn resolve_home_dir(eval: &RenderEvalOptions) -> Option<String> {
    clean_non_empty(eval.home_dir.as_deref())
        .or_else(|| clean_non_empty(std::env::var("HOME").ok().as_deref()))
        .or_else(|| clean_non_empty(std::env::var("USERPROFILE").ok().as_deref()))
}

fn normalize_path(raw: &str) -> String {
    let replaced = raw.trim().replace('\\', "/");
    let mut collapsed = String::with_capacity(replaced.len());
    let mut prev_slash = false;
    for ch in replaced.chars() {
        if ch == '/' {
            if !prev_slash {
                collapsed.push('/');
            }
            prev_slash = true;
        } else {
            collapsed.push(ch);
            prev_slash = false;
        }
    }

    if is_bare_windows_drive(&collapsed) {
        return format!("{collapsed}/");
    }
    if collapsed == "/" || is_windows_drive_root(&collapsed) {
        return collapsed;
    }

    while collapsed.ends_with('/') && collapsed.len() > 1 && !is_windows_drive_root(&collapsed) {
        collapsed.pop();
    }
    collapsed
}

fn is_bare_windows_drive(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn is_windows_drive_root(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() == 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'/'
}

fn is_windows_drive_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes.len() == 2 || bytes[2] == b'/')
}

fn path_prefix_strip<'a>(path: &'a str, prefix: &str) -> Option<&'a str> {
    if prefix.is_empty() || prefix == "/" || is_windows_drive_root(prefix) {
        return None;
    }
    let case_insensitive = is_windows_drive_path(path) && is_windows_drive_path(prefix);
    let matches_exact = if case_insensitive {
        path.eq_ignore_ascii_case(prefix)
    } else {
        path == prefix
    };
    if matches_exact {
        return Some("");
    }
    if path.len() > prefix.len() && path.as_bytes().get(prefix.len()) == Some(&b'/') {
        let head = path.get(..prefix.len())?;
        let head_matches = if case_insensitive {
            head.eq_ignore_ascii_case(prefix)
        } else {
            head == prefix
        };
        if head_matches {
            return Some(&path[prefix.len() + 1..]);
        }
    }
    None
}

fn apply_tilde(norm_path: &str, home_norm: Option<&str>) -> String {
    if let Some(home) = home_norm
        && let Some(rest) = path_prefix_strip(norm_path, home)
    {
        return if rest.is_empty() {
            "~".to_owned()
        } else {
            format!("~/{rest}")
        };
    }
    norm_path.to_owned()
}

fn path_basename(norm_path: &str) -> String {
    if norm_path == "/" || is_windows_drive_root(norm_path) {
        return norm_path.to_owned();
    }
    norm_path
        .split('/')
        .rfind(|seg| !seg.is_empty())
        .unwrap_or(norm_path)
        .to_owned()
}

fn fish_abbreviate_segment(seg: &str) -> String {
    let mut graphemes = seg.graphemes(true);
    let Some(first) = graphemes.next() else {
        return String::new();
    };
    if first == "."
        && let Some(second) = graphemes.next()
    {
        return format!(".{second}");
    }
    first.to_owned()
}

fn format_fish(tilded: &str) -> String {
    if tilded == "/" || tilded == "~" || is_windows_drive_root(tilded) {
        return tilded.to_owned();
    }

    if let Some(rest) = tilded.strip_prefix("~/") {
        let segs: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
        if segs.is_empty() {
            return "~".to_owned();
        }
        let mut out = Vec::with_capacity(segs.len() + 1);
        out.push("~".to_owned());
        for seg in &segs[..segs.len() - 1] {
            out.push(fish_abbreviate_segment(seg));
        }
        out.push(segs[segs.len() - 1].to_owned());
        return out.join("/");
    }

    if let Some(rest) = tilded.strip_prefix('/') {
        let segs: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
        if segs.is_empty() {
            return "/".to_owned();
        }
        let mut out = Vec::with_capacity(segs.len());
        for seg in &segs[..segs.len() - 1] {
            out.push(fish_abbreviate_segment(seg));
        }
        out.push(segs[segs.len() - 1].to_owned());
        return format!("/{}", out.join("/"));
    }

    if is_windows_drive_path(tilded) && tilded.len() > 3 {
        let drive = &tilded[..2];
        let rest = &tilded[3..];
        let segs: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
        if segs.is_empty() {
            return format!("{drive}/");
        }
        let mut out = Vec::with_capacity(segs.len());
        for seg in &segs[..segs.len() - 1] {
            out.push(fish_abbreviate_segment(seg));
        }
        out.push(segs[segs.len() - 1].to_owned());
        return format!("{drive}/{}", out.join("/"));
    }

    let segs: Vec<&str> = tilded.split('/').filter(|s| !s.is_empty()).collect();
    if segs.is_empty() {
        return tilded.to_owned();
    }
    let mut out = Vec::with_capacity(segs.len());
    for seg in &segs[..segs.len() - 1] {
        out.push(fish_abbreviate_segment(seg));
    }
    out.push(segs[segs.len() - 1].to_owned());
    out.join("/")
}

fn format_cwd_path(
    norm_path: &str,
    home_norm: Option<&str>,
    project_norm: Option<&str>,
    style: &str,
    max_segments: usize,
) -> String {
    match style {
        "fish" => {
            let tilded = apply_tilde(norm_path, home_norm);
            format_fish(&tilded)
        }
        "basename" => path_basename(norm_path),
        "segments" => {
            let tilded = apply_tilde(norm_path, home_norm);
            if tilded == "/" || tilded == "~" || is_windows_drive_root(&tilded) {
                return tilded;
            }
            let segs: Vec<&str> = tilded.split('/').filter(|s| !s.is_empty()).collect();
            if segs.len() <= max_segments {
                tilded
            } else {
                segs[segs.len() - max_segments..].join("/")
            }
        }
        "project_relative" => {
            if let Some(proj) = project_norm
                && let Some(rest) = path_prefix_strip(norm_path, proj)
            {
                return if rest.is_empty() {
                    path_basename(proj)
                } else {
                    rest.to_owned()
                };
            }
            apply_tilde(norm_path, home_norm)
        }
        _ => apply_tilde(norm_path, home_norm),
    }
}

// ---------------------------------------------------------------------------
// terminal_width
// ---------------------------------------------------------------------------

static TERMINAL_WIDTH_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "show_unit",
        label: "Show Unit",
        description: "Append 'c' unit suffix when not in raw mode.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
];

static TERMINAL_WIDTH_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::Zero,
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static TERMINAL_WIDTH_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::TERMINAL_WIDTH,
    display_name: "Terminal Width",
    description: "Displays the host terminal column width.",
    category: WidgetCategory::WorkspaceHost,
    keywords: &["terminal", "width", "columns", "cols", "size"],
    options: TERMINAL_WIDTH_OPTIONS,
    supported_hide_conditions: TERMINAL_WIDTH_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_number_format: true,
        ..WidgetCapabilities::NONE
    },
};

/// Live terminal width widget (`A13`).
pub struct TerminalWidthWidget;

impl Widget for TerminalWidthWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &TERMINAL_WIDTH_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f07e}")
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
        let show_unit = bag.get_bool("show_unit", true);

        let width = ctx.payload.terminal_width;
        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = width.is_none();
        signals.is_empty = width.is_none();
        signals.is_zero = width == Some(0);

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(cols) = width else {
            return WidgetOutput::Hidden;
        };

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);
        spans.push(OutputSpan::value(format_u64(cols as u64, nf)));
        if !raw_mode && show_unit {
            spans.push(OutputSpan::label("c"));
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(Severity::Normal))
    }
}

// ---------------------------------------------------------------------------
// memory
// ---------------------------------------------------------------------------

static MEMORY_FORMATS: &[EnumVariant] = &[
    EnumVariant {
        value: "used_total",
        label: "Used / Total",
        description: "Show used and total physical RAM (e.g., 12GiB/32GiB).",
    },
    EnumVariant {
        value: "used",
        label: "Used Only",
        description: "Show only used physical RAM.",
    },
    EnumVariant {
        value: "percent",
        label: "Percent",
        description: "Show percentage of physical RAM used.",
    },
    EnumVariant {
        value: "used_percent",
        label: "Used + Percent",
        description: "Show used RAM followed by percentage in parentheses.",
    },
];

static MEMORY_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "format",
        label: "Format",
        description: "How host memory usage is formatted.",
        kind: OptionKind::Enum {
            variants: MEMORY_FORMATS,
        },
        default: OptionDefault::Text("used_total"),
    },
    OptionDescriptor {
        key: "warn_percent",
        label: "Warning Threshold (%)",
        description: "Usage percentage at or above which severity becomes Warning.",
        kind: OptionKind::Int {
            min: 1,
            max: 100,
            step: 5,
        },
        default: OptionDefault::Int(75),
    },
    OptionDescriptor {
        key: "critical_percent",
        label: "Critical Threshold (%)",
        description: "Usage percentage at or above which severity becomes Critical.",
        kind: OptionKind::Int {
            min: 1,
            max: 100,
            step: 5,
        },
        default: OptionDefault::Int(90),
    },
];

static MEMORY_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::Zero,
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static MEMORY_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::MEMORY,
    display_name: "Host Memory",
    description: "Displays host physical RAM usage with IEC units and threshold severities.",
    category: WidgetCategory::WorkspaceHost,
    keywords: &["memory", "ram", "host", "system", "usage"],
    options: MEMORY_OPTIONS,
    supported_hide_conditions: MEMORY_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_dim_parens: true,
        supports_number_format: true,
        ..WidgetCapabilities::NONE
    },
};

/// Host RAM usage widget backed by `D5` (`MemoryInfo`) (`D5`).
pub struct MemoryWidget;

impl Widget for MemoryWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &MEMORY_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{e266}")
    }

    fn default_label(&self, _instance: &WidgetInstance) -> &'static str {
        "RAM"
    }

    fn demand(&self, _instance: &WidgetInstance) -> DataDemand {
        DataDemand {
            memory: true,
            ..DataDemand::default()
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
        let fmt = bag.get_enum(
            "format",
            &["used_total", "used", "percent", "used_percent"],
            "used_total",
        );
        let warn_pct = bag.get_int("warn_percent", 1, 100, 75) as f64;
        let crit_pct = bag.get_int("critical_percent", 1, 100, 90) as f64;

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = ctx.memory.is_none();
        signals.is_empty = ctx.memory.is_none();
        signals.is_zero = ctx.memory.is_some_and(|m| m.used_bytes == 0);

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(mem) = ctx.memory else {
            return WidgetOutput::Hidden;
        };

        let pct = if mem.used_percentage.is_finite() {
            mem.used_percentage
        } else if mem.total_bytes > 0 {
            (mem.used_bytes as f64 / mem.total_bytes as f64) * 100.0
        } else {
            0.0
        };

        let severity = if pct >= crit_pct {
            Severity::Critical
        } else if pct >= warn_pct {
            Severity::Warning
        } else {
            Severity::Normal
        };

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);

        match fmt {
            "used" => spans.push(OutputSpan::value(format_bytes_iec(mem.used_bytes, nf))),
            "percent" => spans.push(OutputSpan::value(format_percent(pct, nf))),
            "used_percent" => {
                spans.push(OutputSpan::value(format_bytes_iec(mem.used_bytes, nf)));
                spans.push(OutputSpan::paren(format!(" ({})", format_percent(pct, nf))));
            }
            _ => {
                spans.push(OutputSpan::value(format!(
                    "{}/{}",
                    format_bytes_iec(mem.used_bytes, nf),
                    format_bytes_iec(mem.total_bytes, nf)
                )));
            }
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(severity))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::config::{NumberFormatConfig, NumberFormatMode};
    use crate::ingest::{MemoryInfo, PayloadDecodeStatus, StdinPayload, WorkspacePayload};
    use crate::widgets::{MOCK_NOW_EPOCH_MS, MockScenario};

    #[test]
    fn cwd_formats_posix_and_windows_paths_across_all_styles_deterministically() {
        let widget = CwdWidget;
        let globals = GlobalConfig::default();
        let posix_eval = RenderEvalOptions::default().with_home_dir("/Users/shyguy");

        let working = MockScenario::Working.build_context();

        // tilde
        let tilde_inst = WidgetInstance::new(widget_ids::CWD);
        assert_eq!(
            widget
                .render(&working, &tilde_inst, &globals, posix_eval.clone())
                .plain_text(),
            "~/playground/agy-statusline/src"
        );

        // fish
        let mut fish_inst = tilde_inst.clone();
        fish_inst.options.insert("style".to_owned(), json!("fish"));
        assert_eq!(
            widget
                .render(&working, &fish_inst, &globals, posix_eval.clone())
                .plain_text(),
            "~/p/a/src"
        );

        // basename
        let mut base_inst = tilde_inst.clone();
        base_inst
            .options
            .insert("style".to_owned(), json!("basename"));
        assert_eq!(
            widget
                .render(&working, &base_inst, &globals, posix_eval.clone())
                .plain_text(),
            "src"
        );

        // segments
        let mut seg_inst = tilde_inst.clone();
        seg_inst
            .options
            .insert("style".to_owned(), json!("segments"));
        seg_inst.options.insert("max_segments".to_owned(), json!(2));
        assert_eq!(
            widget
                .render(&working, &seg_inst, &globals, posix_eval.clone())
                .plain_text(),
            "agy-statusline/src"
        );

        // project_relative (inside project vs at project root)
        let mut proj_rel_inst = tilde_inst.clone();
        proj_rel_inst
            .options
            .insert("style".to_owned(), json!("project_relative"));
        assert_eq!(
            widget
                .render(&working, &proj_rel_inst, &globals, posix_eval.clone())
                .plain_text(),
            "src"
        );
        assert_eq!(
            widget
                .render(
                    &MockScenario::Idle.build_context(),
                    &proj_rel_inst,
                    &globals,
                    posix_eval.clone()
                )
                .plain_text(),
            "agy-statusline"
        );

        // source: project
        let mut proj_src = tilde_inst.clone();
        proj_src
            .options
            .insert("source".to_owned(), json!("project"));
        assert_eq!(
            widget
                .render(&working, &proj_src, &globals, posix_eval.clone())
                .plain_text(),
            "~/playground/agy-statusline"
        );

        // Root path edge case
        let root_ctx = RenderContext::new(
            StdinPayload {
                cwd: Some("/".to_owned()),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            MOCK_NOW_EPOCH_MS,
        );
        assert_eq!(
            widget
                .render(&root_ctx, &fish_inst, &globals, posix_eval)
                .plain_text(),
            "/"
        );
        assert_eq!(
            widget
                .render(
                    &root_ctx,
                    &base_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "/"
        );

        // Windows paths with backslashes and case-insensitive drive match
        let win_eval = RenderEvalOptions::default().with_home_dir(r"C:\Users\Alice");
        let win_ctx = RenderContext::new(
            StdinPayload {
                workspace: Some(WorkspacePayload {
                    current_dir: Some(r"c:\users\alice\Projects\demo\src".to_owned()),
                    project_dir: Some(r"C:\Users\Alice\Projects\demo".to_owned()),
                    ..WorkspacePayload::default()
                }),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            MOCK_NOW_EPOCH_MS,
        );
        assert_eq!(
            widget
                .render(&win_ctx, &tilde_inst, &globals, win_eval.clone())
                .plain_text(),
            "~/Projects/demo/src"
        );
        assert_eq!(
            widget
                .render(&win_ctx, &fish_inst, &globals, win_eval.clone())
                .plain_text(),
            "~/P/d/src"
        );
        assert_eq!(
            widget
                .render(&win_ctx, &proj_rel_inst, &globals, win_eval)
                .plain_text(),
            "src"
        );

        // Windows drive root
        let win_root = RenderContext::new(
            StdinPayload {
                cwd: Some(r"C:\".to_owned()),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            MOCK_NOW_EPOCH_MS,
        );
        assert_eq!(
            widget
                .render(
                    &win_root,
                    &fish_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "C:/"
        );
        assert!(
            widget
                .render(
                    &RenderContext::default(),
                    &tilde_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );
    }

    #[test]
    fn terminal_width_and_memory_respect_number_format_thresholds_and_demand() {
        let globals = GlobalConfig::default();

        // terminal_width
        let tw = TerminalWidthWidget;
        let tw_inst = WidgetInstance::new(widget_ids::TERMINAL_WIDTH);
        assert_eq!(
            tw.render(
                &MockScenario::Idle.build_context(),
                &tw_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
            "120c"
        );

        let mut raw_tw = tw_inst.clone();
        raw_tw.raw = Some(true);
        assert_eq!(
            tw.render(
                &MockScenario::Idle.build_context(),
                &raw_tw,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
            "120"
        );
        assert!(
            tw.render(
                &RenderContext::default(),
                &tw_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .is_hidden()
        );

        // memory
        let mem = MemoryWidget;
        let mut mem_inst = WidgetInstance::new(widget_ids::MEMORY);
        assert!(mem.demand(&mem_inst).memory);

        let idle = MockScenario::Idle.build_context();
        assert_eq!(
            mem.render(&idle, &mem_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "RAM 12GiB/32GiB"
        );
        assert_eq!(
            mem.render(&idle, &mem_inst, &globals, RenderEvalOptions::default())
                .as_segment()
                .unwrap()
                .severity,
            Severity::Normal
        );

        // HighContext has 26/32 GiB = 81.25% -> Warning (default warn=75, crit=90)
        let high = MockScenario::HighContext.build_context();
        assert_eq!(
            mem.render(&high, &mem_inst, &globals, RenderEvalOptions::default())
                .as_segment()
                .unwrap()
                .severity,
            Severity::Warning
        );

        // Critical threshold
        let mut crit_ctx = idle;
        crit_ctx.memory = Some(MemoryInfo {
            total_bytes: 16 * 1_024 * 1_024 * 1_024,
            used_bytes: 15 * 1_024 * 1_024 * 1_024,
            available_bytes: 1_024 * 1_024 * 1_024,
            used_percentage: 93.75,
        });
        mem_inst
            .options
            .insert("format".to_owned(), json!("used_percent"));
        mem_inst.number_format = Some(NumberFormatConfig {
            mode: NumberFormatMode::Whole,
            decimals: None,
        });
        let crit_out = mem.render(&crit_ctx, &mem_inst, &globals, RenderEvalOptions::default());
        assert_eq!(crit_out.plain_text(), "RAM 15GiB (94%)");
        assert_eq!(crit_out.as_segment().unwrap().severity, Severity::Critical);

        assert!(
            mem.render(
                &RenderContext::default(),
                &mem_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .is_hidden()
        );
    }

    #[test]
    fn env_widgets_configurable_labels_and_memory_default() {
        let globals = GlobalConfig::default();
        let idle = MockScenario::Idle.build_context();
        let eval = RenderEvalOptions::default().with_home_dir("/Users/shyguy");

        assert!(CwdWidget.descriptor().capabilities.supports_label);
        assert!(TerminalWidthWidget.descriptor().capabilities.supports_label);
        assert!(MemoryWidget.descriptor().capabilities.supports_label);

        let mem_inst = WidgetInstance::new(widget_ids::MEMORY);
        assert_eq!(MemoryWidget.default_label(&mem_inst), "RAM");
        assert_eq!(
            MemoryWidget
                .render(
                    &idle,
                    &mem_inst.clone().with_label("mem"),
                    &globals,
                    eval.clone()
                )
                .plain_text(),
            "mem 12GiB/32GiB"
        );
        assert_eq!(
            MemoryWidget
                .render(&idle, &mem_inst.with_label(""), &globals, eval.clone())
                .plain_text(),
            "12GiB/32GiB"
        );

        assert_eq!(
            CwdWidget
                .render(
                    &idle,
                    &WidgetInstance::new(widget_ids::CWD).with_label("dir"),
                    &globals,
                    eval.clone()
                )
                .plain_text(),
            "dir ~/playground/agy-statusline"
        );
        assert_eq!(
            TerminalWidthWidget
                .render(
                    &idle,
                    &WidgetInstance::new(widget_ids::TERMINAL_WIDTH).with_label("w"),
                    &globals,
                    eval
                )
                .plain_text(),
            "w 120c"
        );
    }
}
