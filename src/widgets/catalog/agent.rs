//! Agent runtime, confirmation, activity, subagents, and task widgets (`A1`, `A2`, `A9`).

use crate::config::{GlobalConfig, HideCondition, WidgetInstance, widget_ids};
use crate::ingest::{DataDemand, RenderContext, is_subagent_active};
use crate::widgets::catalog::{clean_non_empty, push_icon_prefix, push_label_prefix};
use crate::widgets::contract::{
    OutputSpan, RenderEvalOptions, RenderedSegment, Severity, Widget, WidgetCapabilities,
    WidgetCategory, WidgetDescriptor, WidgetOutput, effective_raw,
};
use crate::widgets::format::{effective_number_format, format_u64};
use crate::widgets::hide::{HideSignals, should_hide};
use crate::widgets::options::{
    EnumVariant, ICON_OPTION, OptionBag, OptionDefault, OptionDescriptor, OptionKind,
};
use crate::widgets::registry::WidgetRegistry;

pub(crate) fn register(registry: &mut WidgetRegistry) {
    registry
        .register(AgentStateWidget)
        .expect("agent_state ID must be unique");
    registry
        .register(ToolConfirmationWidget)
        .expect("tool_confirmation ID must be unique");
    registry
        .register(ActivityWidget)
        .expect("activity ID must be unique");
    registry
        .register(SubagentsWidget)
        .expect("subagents ID must be unique");
    registry
        .register(TasksWidget)
        .expect("tasks ID must be unique");
}

// ---------------------------------------------------------------------------
// agent_state
// ---------------------------------------------------------------------------

static AGENT_STATE_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "show_indicator",
        label: "Show Indicator",
        description: "Show a compact ASCII state marker (*, >, !, x) before the state text.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
    OptionDescriptor {
        key: "uppercase",
        label: "Uppercase",
        description: "Render the agent state in uppercase.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
    OptionDescriptor {
        key: "show_tool",
        label: "Show Active Tool",
        description: "Append the active tool name in parentheses when running a tool.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(false),
    },
];

static AGENT_STATE_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::NoData,
    HideCondition::DefaultValue,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static AGENT_STATE_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::AGENT_STATE,
    display_name: "Agent State",
    description: "Displays the current Antigravity agent lifecycle state.",
    category: WidgetCategory::AgentRuntime,
    keywords: &["agent", "state", "status", "idle", "working", "error"],
    options: AGENT_STATE_OPTIONS,
    supported_hide_conditions: AGENT_STATE_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_dim_parens: true,
        ..WidgetCapabilities::NONE
    },
};

/// Displays the live Antigravity agent lifecycle state (`A1`).
pub struct AgentStateWidget;

impl Widget for AgentStateWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &AGENT_STATE_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f135}")
    }

    fn render(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let bag = OptionBag::from_instance(instance);
        let raw_state = clean_non_empty(ctx.payload.agent_state.as_deref());
        let confirm_pending = ctx.payload.tool_confirmation_pending == Some(true);

        let upper_owned = raw_state.as_deref().map(str::to_ascii_uppercase);
        let (canonical_state, severity, indicator, is_default) = match upper_owned.as_deref() {
            Some("ERROR" | "FAILED") => ("ERROR", Severity::Critical, "x", false),
            _ if confirm_pending => {
                let label = match upper_owned.as_deref() {
                    Some("WAITING_FOR_CONFIRMATION") => "WAITING_FOR_CONFIRMATION",
                    _ => "TOOL_CONFIRM",
                };
                (label, Severity::Warning, "!", false)
            }
            Some("TOOL_CONFIRM" | "WAITING_FOR_CONFIRMATION") => (
                upper_owned.as_deref().unwrap_or("TOOL_CONFIRM"),
                Severity::Warning,
                "!",
                false,
            ),
            Some("WORKING" | "THINKING" | "TOOL_USE" | "RUNNING") => (
                upper_owned.as_deref().unwrap_or("WORKING"),
                Severity::Info,
                ">",
                false,
            ),
            Some("IDLE") => ("IDLE", Severity::Normal, "*", true),
            Some(other) => (other, Severity::Normal, "*", false),
            None => ("IDLE", Severity::Normal, "*", true),
        };

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = raw_state.is_none() && !confirm_pending;
        signals.is_default_value = is_default;
        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }

        let raw_mode = effective_raw(instance, globals);
        let uppercase = bag.get_bool("uppercase", true);
        let show_indicator = bag.get_bool("show_indicator", true);
        let show_tool = bag.get_bool("show_tool", false);

        let display_state = if uppercase {
            canonical_state.to_ascii_uppercase()
        } else {
            canonical_state.to_ascii_lowercase()
        };

        let mut spans = Vec::new();
        let has_icon = push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);

        if !raw_mode && show_indicator && (!has_icon || bag.contains_key("show_indicator")) {
            spans.push(OutputSpan::label(indicator));
            spans.push(OutputSpan::normal(" "));
        }

        spans.push(OutputSpan::value(display_state));

        if show_tool
            && let Some(tool) = clean_non_empty(
                ctx.payload
                    .agent
                    .as_ref()
                    .and_then(|a| a.current_tool.as_deref()),
            )
        {
            spans.push(OutputSpan::paren(format!(" ({tool})")));
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(severity))
    }
}

// ---------------------------------------------------------------------------
// tool_confirmation
// ---------------------------------------------------------------------------

static TOOL_CONFIRM_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "label",
        label: "Alert Label",
        description: "Label displayed when a tool confirmation is pending.",
        kind: OptionKind::Text {
            placeholder: "CONFIRM",
            max_len: Some(32),
        },
        default: OptionDefault::Text("CONFIRM"),
    },
    OptionDescriptor {
        key: "show_tool",
        label: "Show Pending Tool",
        description: "Append the pending tool name when waiting for confirmation.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
];

static TOOL_CONFIRM_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::DefaultValue,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static TOOL_CONFIRM_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::TOOL_CONFIRMATION,
    display_name: "Tool Confirmation",
    description: "Highlights when the agent is blocked awaiting user tool approval.",
    category: WidgetCategory::AgentRuntime,
    keywords: &["tool", "confirmation", "confirm", "approval", "prompt"],
    options: TOOL_CONFIRM_OPTIONS,
    supported_hide_conditions: TOOL_CONFIRM_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_dim_parens: true,
        ..WidgetCapabilities::NONE
    },
};

/// Pending tool confirmation alert widget (`A2`).
pub struct ToolConfirmationWidget;

impl Widget for ToolConfirmationWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &TOOL_CONFIRM_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f071}")
    }

    fn render(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let bag = OptionBag::from_instance(instance);
        let pending = ctx.payload.tool_confirmation_pending == Some(true);

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = ctx.payload.tool_confirmation_pending.is_none();
        signals.is_default_value = !pending;
        signals.is_empty = !pending;

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }

        let raw_mode = effective_raw(instance, globals);
        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);

        if !pending {
            spans.push(OutputSpan::muted("OK"));
            return WidgetOutput::Visible(
                RenderedSegment::new(spans).with_severity(Severity::Normal),
            );
        }

        let label = clean_non_empty(Some(bag.get_str("label", "CONFIRM")))
            .unwrap_or_else(|| "CONFIRM".to_owned());
        spans.push(OutputSpan::value(label));

        if bag.get_bool("show_tool", true)
            && let Some(tool) = clean_non_empty(
                ctx.payload
                    .agent
                    .as_ref()
                    .and_then(|a| a.current_tool.as_deref()),
            )
        {
            spans.push(OutputSpan::paren(format!(" ({tool})")));
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(Severity::Warning))
    }
}

// ---------------------------------------------------------------------------
// activity
// ---------------------------------------------------------------------------

static ACTIVITY_PARTS: &[EnumVariant] = &[
    EnumVariant {
        value: "agent",
        label: "Agent & Tool",
        description: "Active non-default agent name and/or current tool.",
    },
    EnumVariant {
        value: "subagents",
        label: "Subagents",
        description: "Active and total subagent counts.",
    },
    EnumVariant {
        value: "tasks",
        label: "Tasks",
        description: "Tracked task count when greater than zero.",
    },
    EnumVariant {
        value: "artifacts",
        label: "Artifacts",
        description: "Produced artifact count when greater than zero.",
    },
    EnumVariant {
        value: "pending",
        label: "Pending Inputs",
        description: "Queued user input count when greater than zero.",
    },
];

static ACTIVITY_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "parts",
        label: "Parts",
        description: "Ordered activity counters included in the summary.",
        kind: OptionKind::MultiSelect {
            variants: ACTIVITY_PARTS,
        },
        default: OptionDefault::TextList(&["agent", "subagents", "tasks", "pending"]),
    },
];

static ACTIVITY_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::Zero,
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static ACTIVITY_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::ACTIVITY,
    display_name: "Activity",
    description: "Compact multi-signal summary of active agent, tool, subagents, tasks, and pending inputs.",
    category: WidgetCategory::AgentRuntime,
    keywords: &[
        "activity",
        "agent",
        "tool",
        "subagents",
        "tasks",
        "artifacts",
        "pending",
    ],
    options: ACTIVITY_OPTIONS,
    supported_hide_conditions: ACTIVITY_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_number_format: true,
        ..WidgetCapabilities::NONE
    },
};

/// Compact multi-agent and task activity summary widget (`A9`).
pub struct ActivityWidget;

impl Widget for ActivityWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &ACTIVITY_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f0e7}")
    }

    fn render(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let bag = OptionBag::from_instance(instance);
        let nf = effective_number_format(instance, globals);
        let raw_mode = effective_raw(instance, globals);
        let parts = bag.get_multi_select(
            "parts",
            &["agent", "subagents", "tasks", "artifacts", "pending"],
            &["agent", "subagents", "tasks", "pending"],
        );

        let has_backing_data = ctx.payload.agent.is_some()
            || ctx.payload.agent_state.is_some()
            || !ctx.payload.subagents.is_empty()
            || ctx.payload.task_count.is_some()
            || ctx.payload.artifact_count.is_some()
            || ctx.payload.pending_input_count.is_some();

        let agent_name =
            clean_non_empty(ctx.payload.agent.as_ref().and_then(|a| a.name.as_deref()))
                .filter(|name| !name.eq_ignore_ascii_case("default"));
        let current_tool = clean_non_empty(
            ctx.payload
                .agent
                .as_ref()
                .and_then(|a| a.current_tool.as_deref()),
        );

        let total_subagents = ctx.payload.subagents.len();
        let active_subagents = ctx
            .payload
            .subagents
            .iter()
            .filter(|sub| is_subagent_active(sub))
            .count();
        let task_count = ctx.payload.task_count.unwrap_or(0);
        let artifact_count = ctx.payload.artifact_count.unwrap_or(0);
        let pending_count = ctx.payload.pending_input_count.unwrap_or(0);

        let mut summary_parts = Vec::new();
        let mut has_active_work = false;
        let mut has_pending_warning = false;

        for part in &parts {
            match part.as_str() {
                "agent" => match (&agent_name, &current_tool) {
                    (Some(name), Some(tool)) => {
                        summary_parts.push(format!("{name}:{tool}"));
                        has_active_work = true;
                    }
                    (None, Some(tool)) => {
                        summary_parts.push(tool.clone());
                        has_active_work = true;
                    }
                    (Some(name), None) => {
                        summary_parts.push(name.clone());
                        has_active_work = true;
                    }
                    (None, None) => {}
                },
                "subagents" if total_subagents > 0 => {
                    if active_subagents > 0 {
                        has_active_work = true;
                    }
                    let count_str = format!(
                        "{}/{}",
                        format_u64(active_subagents as u64, nf),
                        format_u64(total_subagents as u64, nf)
                    );
                    if raw_mode {
                        summary_parts.push(count_str);
                    } else {
                        summary_parts.push(format!("{count_str} sub"));
                    }
                }
                "tasks" if task_count > 0 => {
                    let n = format_u64(task_count, nf);
                    if raw_mode {
                        summary_parts.push(n);
                    } else {
                        summary_parts.push(format!("{n} tasks"));
                    }
                }
                "artifacts" if artifact_count > 0 => {
                    let n = format_u64(artifact_count, nf);
                    if raw_mode {
                        summary_parts.push(n);
                    } else {
                        summary_parts.push(format!("{n} art"));
                    }
                }
                "pending" if pending_count > 0 => {
                    has_pending_warning = true;
                    let n = format_u64(pending_count, nf);
                    if raw_mode {
                        summary_parts.push(n);
                    } else {
                        summary_parts.push(format!("{n} pending"));
                    }
                }
                _ => {}
            }
        }

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = !has_backing_data;
        signals.is_zero = summary_parts.is_empty();
        signals.is_empty = summary_parts.is_empty();

        if should_hide(&instance.hide_when, signals, eval.clone()) || !has_backing_data {
            return WidgetOutput::Hidden;
        }

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);

        if summary_parts.is_empty() {
            let fallback = if signals.is_idle { "idle" } else { "0" };
            spans.push(OutputSpan::muted(fallback));
            return WidgetOutput::Visible(
                RenderedSegment::new(spans).with_severity(Severity::Normal),
            );
        }

        spans.push(OutputSpan::value(summary_parts.join(" ")));
        let severity = if has_pending_warning {
            Severity::Warning
        } else if has_active_work {
            Severity::Info
        } else {
            Severity::Normal
        };

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(severity))
    }
}

// ---------------------------------------------------------------------------
// subagents
// ---------------------------------------------------------------------------

static SUBAGENT_MODES: &[EnumVariant] = &[
    EnumVariant {
        value: "active_total_stale",
        label: "Active / Total (Stale)",
        description: "Show active/total subagents with archived stale count when non-zero (e.g., 1/2 (4)).",
    },
    EnumVariant {
        value: "active_total",
        label: "Active / Total",
        description: "Show active/total subagents (e.g., 1/2).",
    },
    EnumVariant {
        value: "total",
        label: "Total",
        description: "Show total tracked subagents.",
    },
    EnumVariant {
        value: "active",
        label: "Active",
        description: "Show currently active subagents.",
    },
    EnumVariant {
        value: "roles",
        label: "Roles",
        description: "List active/tracked subagent role labels.",
    },
];

static SUBAGENTS_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "mode",
        label: "Display Mode",
        description: "How subagent counts or roles are formatted.",
        kind: OptionKind::Enum {
            variants: SUBAGENT_MODES,
        },
        default: OptionDefault::Text("active_total_stale"),
    },
];

static SUBAGENTS_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::Zero,
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static SUBAGENTS_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::SUBAGENTS,
    display_name: "Subagents",
    description: "Displays active/total subagent counts or role labels.",
    category: WidgetCategory::AgentRuntime,
    keywords: &["subagents", "agents", "workers", "roles", "parallel"],
    options: SUBAGENTS_OPTIONS,
    supported_hide_conditions: SUBAGENTS_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_dim_parens: true,
        supports_number_format: true,
        ..WidgetCapabilities::NONE
    },
};

/// Standalone subagent counter and role list widget (`A9`).
pub struct SubagentsWidget;

impl Widget for SubagentsWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &SUBAGENTS_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f0c0}")
    }

    fn default_label(&self, _instance: &WidgetInstance) -> &'static str {
        "sub"
    }

    fn demand(&self, _instance: &WidgetInstance) -> DataDemand {
        DataDemand {
            subagents_tracker: true,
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
        let nf = effective_number_format(instance, globals);
        let raw_mode = effective_raw(instance, globals);
        let mode = bag.get_enum(
            "mode",
            &[
                "active_total_stale",
                "active_total",
                "total",
                "active",
                "roles",
            ],
            "active_total_stale",
        );

        let (active, total, stale) = if let Some(snap) = ctx.subagents_tracker {
            (snap.active, snap.total, snap.stale)
        } else {
            let active = ctx
                .payload
                .subagents
                .iter()
                .filter(|sub| is_subagent_active(sub))
                .count();
            (active, ctx.payload.subagents.len(), 0)
        };

        let roles: Vec<String> = ctx
            .payload
            .subagents
            .iter()
            .filter_map(|sub| {
                clean_non_empty(sub.role.as_deref()).or_else(|| clean_non_empty(sub.id.as_deref()))
            })
            .collect();

        let (relevant_count, value_text, stale_suffix) = match mode {
            "total" => (total, format_u64(total as u64, nf), None),
            "active" => (active, format_u64(active as u64, nf), None),
            "roles" => (roles.len(), roles.join(", "), None),
            "active_total" => (
                total.max(active),
                format!(
                    "{}/{}",
                    format_u64(active as u64, nf),
                    format_u64(total as u64, nf)
                ),
                None,
            ),
            _ => (
                total.saturating_add(stale).max(active),
                format!(
                    "{}/{}",
                    format_u64(active as u64, nf),
                    format_u64(total as u64, nf)
                ),
                (stale > 0).then(|| format_u64(stale as u64, nf)),
            ),
        };

        let has_tracker_data = match mode {
            "active_total_stale" => active > 0 || total > 0 || stale > 0,
            "roles" => !roles.is_empty(),
            _ => active > 0 || total > 0,
        };

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = ctx.payload.subagents.is_empty() && !has_tracker_data;
        signals.is_empty = (ctx.payload.subagents.is_empty() && !has_tracker_data)
            || (mode == "roles" && roles.is_empty());
        signals.is_zero = relevant_count == 0;

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        if mode == "roles" && roles.is_empty() {
            return WidgetOutput::Hidden;
        }

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);
        spans.push(OutputSpan::value(value_text));
        if let Some(stale_text) = stale_suffix {
            spans.push(OutputSpan::normal(" "));
            spans.push(OutputSpan::paren("("));
            spans.push(OutputSpan::muted(stale_text));
            spans.push(OutputSpan::paren(")"));
        }

        let severity = if active > 0 {
            Severity::Info
        } else {
            Severity::Normal
        };
        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(severity))
    }
}

// ---------------------------------------------------------------------------
// tasks
// ---------------------------------------------------------------------------

static TASKS_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "show_artifacts",
        label: "Show Artifacts",
        description: "Include artifact count alongside tasks when non-zero.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(false),
    },
    OptionDescriptor {
        key: "show_pending",
        label: "Show Pending",
        description: "Include pending user input count when greater than zero.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
];

static TASKS_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::Zero,
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static TASKS_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::TASKS,
    display_name: "Tasks",
    description: "Displays tracked task, artifact, and pending input counts.",
    category: WidgetCategory::AgentRuntime,
    keywords: &["tasks", "artifacts", "pending", "todo", "counts"],
    options: TASKS_OPTIONS,
    supported_hide_conditions: TASKS_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_number_format: true,
        ..WidgetCapabilities::NONE
    },
};

/// Standalone task, artifact, and pending input counter widget (`A9`).
pub struct TasksWidget;

impl Widget for TasksWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &TASKS_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f0ae}")
    }

    fn render(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let bag = OptionBag::from_instance(instance);
        let nf = effective_number_format(instance, globals);
        let raw_mode = effective_raw(instance, globals);
        let show_artifacts = bag.get_bool("show_artifacts", false);
        let show_pending = bag.get_bool("show_pending", true);

        let has_any = ctx.payload.task_count.is_some()
            || (show_artifacts && ctx.payload.artifact_count.is_some())
            || (show_pending && ctx.payload.pending_input_count.is_some());

        let task_count = ctx.payload.task_count.unwrap_or(0);
        let artifact_count = if show_artifacts {
            ctx.payload.artifact_count.unwrap_or(0)
        } else {
            0
        };
        let pending_count = if show_pending {
            ctx.payload.pending_input_count.unwrap_or(0)
        } else {
            0
        };

        let all_zero = task_count == 0 && artifact_count == 0 && pending_count == 0;

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = !has_any;
        signals.is_zero = all_zero;
        signals.is_empty = !has_any || all_zero;

        if should_hide(&instance.hide_when, signals, eval.clone()) || !has_any {
            return WidgetOutput::Hidden;
        }

        let mut parts = Vec::new();
        if ctx.payload.task_count.is_some() {
            let n = format_u64(task_count, nf);
            if raw_mode {
                parts.push(n);
            } else {
                parts.push(format!("tasks:{n}"));
            }
        }
        if show_artifacts
            && (artifact_count > 0 || (parts.is_empty() && ctx.payload.artifact_count.is_some()))
        {
            let n = format_u64(artifact_count, nf);
            if raw_mode {
                parts.push(format!("a:{n}"));
            } else {
                parts.push(format!("art:{n}"));
            }
        }
        if show_pending
            && (pending_count > 0
                || (parts.is_empty() && ctx.payload.pending_input_count.is_some()))
        {
            let n = format_u64(pending_count, nf);
            if raw_mode {
                parts.push(format!("p:{n}"));
            } else {
                parts.push(format!("pending:{n}"));
            }
        }

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);
        spans.push(OutputSpan::value(parts.join(" ")));

        let severity = if pending_count > 0 {
            Severity::Warning
        } else {
            Severity::Normal
        };
        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(severity))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::ingest::{
        AgentPayload, PayloadDecodeStatus, StdinPayload, SubagentPayload, SubagentsTrackerSnapshot,
    };
    use crate::widgets::{MockScenario, SpanRole};

    #[test]
    fn agent_state_renders_lifecycle_states_severities_raw_and_hide() {
        let widget = AgentStateWidget;
        let inst = WidgetInstance::new(widget_ids::AGENT_STATE);
        let globals = GlobalConfig::default();

        let idle = widget.render(
            &MockScenario::Idle.build_context(),
            &inst,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(idle.plain_text(), "* IDLE");
        assert_eq!(idle.as_segment().unwrap().severity, Severity::Normal);

        let working = widget.render(
            &MockScenario::Working.build_context(),
            &inst,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(working.plain_text(), "> WORKING");
        assert_eq!(working.as_segment().unwrap().severity, Severity::Info);

        let confirm = widget.render(
            &MockScenario::ToolConfirm.build_context(),
            &inst,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(confirm.plain_text(), "! TOOL_CONFIRM");
        assert_eq!(confirm.as_segment().unwrap().severity, Severity::Warning);

        let err = widget.render(
            &MockScenario::Error.build_context(),
            &inst,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(err.plain_text(), "x ERROR");
        assert_eq!(err.as_segment().unwrap().severity, Severity::Critical);

        let mut raw_inst = inst.clone();
        raw_inst.raw = Some(true);
        raw_inst.options.insert("icon".to_owned(), json!("🤖"));
        let raw_out = widget.render(
            &MockScenario::Working.build_context(),
            &raw_inst,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(raw_out.plain_text(), "WORKING");

        let mut tool_inst = inst.clone();
        tool_inst
            .options
            .insert("show_tool".to_owned(), json!(true));
        tool_inst
            .options
            .insert("uppercase".to_owned(), json!(false));
        let tool_out = widget.render(
            &MockScenario::Working.build_context(),
            &tool_inst,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(tool_out.plain_text(), "> working (edit_file)");

        let empty_ctx = RenderContext::default();
        let fallback = widget.render(&empty_ctx, &inst, &globals, RenderEvalOptions::default());
        assert_eq!(fallback.plain_text(), "* IDLE");

        let hide_nodata = inst.clone().with_hide_when(vec![HideCondition::NoData]);
        assert!(
            widget
                .render(
                    &empty_ctx,
                    &hide_nodata,
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );
        let hide_idle = inst.with_hide_when(vec![HideCondition::Idle]);
        assert!(
            widget
                .render(
                    &MockScenario::Idle.build_context(),
                    &hide_idle,
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );
    }

    #[test]
    fn tool_confirmation_handles_pending_ok_and_default_value_hiding() {
        let widget = ToolConfirmationWidget;
        let globals = GlobalConfig::default();
        let inst = WidgetInstance::new(widget_ids::TOOL_CONFIRMATION);

        let idle_ok = widget.render(
            &MockScenario::Idle.build_context(),
            &inst,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(idle_ok.plain_text(), "OK");
        assert_eq!(idle_ok.as_segment().unwrap().severity, Severity::Normal);

        let hide_default = inst
            .clone()
            .with_hide_when(vec![HideCondition::DefaultValue]);
        assert!(
            widget
                .render(
                    &MockScenario::Idle.build_context(),
                    &hide_default,
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );
        assert!(
            widget
                .render(
                    &RenderContext::default(),
                    &hide_default,
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );

        let pending_out = widget.render(
            &MockScenario::ToolConfirm.build_context(),
            &hide_default,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(pending_out.plain_text(), "CONFIRM (run_command)");
        assert_eq!(
            pending_out.as_segment().unwrap().severity,
            Severity::Warning
        );

        let mut custom = inst;
        custom.options.insert("icon".to_owned(), json!("!"));
        custom
            .options
            .insert("label".to_owned(), json!("APPROVE\x1b[31m"));
        custom.options.insert("show_tool".to_owned(), json!(false));
        let custom_out = widget.render(
            &MockScenario::ToolConfirm.build_context(),
            &custom,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(custom_out.plain_text(), "! APPROVE[31m");
        assert!(!custom_out.plain_text().contains('\x1b'));
    }

    #[test]
    fn activity_subagents_and_tasks_handle_active_zero_idle_and_empty_contexts() {
        let globals = GlobalConfig::default();

        // activity
        let act = ActivityWidget;
        let act_inst = WidgetInstance::new(widget_ids::ACTIVITY);
        let working_act = act.render(
            &MockScenario::Working.build_context(),
            &act_inst,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(working_act.plain_text(), "coder:edit_file 1/2 sub 5 tasks");
        assert_eq!(working_act.as_segment().unwrap().severity, Severity::Info);

        let confirm_act = act.render(
            &MockScenario::ToolConfirm.build_context(),
            &act_inst,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(
            confirm_act.plain_text(),
            "run_command 0/1 sub 3 tasks 1 pending"
        );
        assert_eq!(
            confirm_act.as_segment().unwrap().severity,
            Severity::Warning
        );

        let hide_idle_act = act_inst.clone().with_hide_when(vec![HideCondition::Idle]);
        assert!(
            act.render(
                &MockScenario::Idle.build_context(),
                &hide_idle_act,
                &globals,
                RenderEvalOptions::default()
            )
            .is_hidden()
        );
        assert!(
            act.render(
                &RenderContext::default(),
                &act_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .is_hidden()
        );

        let zero_ctx = RenderContext::new(
            StdinPayload {
                task_count: Some(0),
                pending_input_count: Some(0),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );
        assert_eq!(
            act.render(&zero_ctx, &act_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "0"
        );
        assert!(
            act.render(
                &zero_ctx,
                &act_inst.with_hide_when(vec![HideCondition::Zero]),
                &globals,
                RenderEvalOptions::default()
            )
            .is_hidden()
        );

        // subagents
        let sub = SubagentsWidget;
        let sub_inst = WidgetInstance::new(widget_ids::SUBAGENTS);
        assert_eq!(
            sub.render(
                &MockScenario::Working.build_context(),
                &sub_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
            "sub 1/2 (2)"
        );
        assert_eq!(
            sub.render(
                &MockScenario::HighContext.build_context(),
                &sub_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
            "sub 2/3 (4)"
        );
        assert_eq!(
            sub.render(
                &MockScenario::ToolConfirm.build_context(),
                &sub_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
            "sub 1/1"
        );

        let mut roles_inst = sub_inst.clone();
        roles_inst.options.insert("mode".to_owned(), json!("roles"));
        assert_eq!(
            sub.render(
                &MockScenario::Working.build_context(),
                &roles_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
            "sub Codebase Researcher, Test Runner"
        );
        assert!(
            sub.render(
                &RenderContext::default(),
                &sub_inst.clone().with_hide_when(vec![HideCondition::Zero]),
                &globals,
                RenderEvalOptions::default()
            )
            .is_hidden()
        );
        assert_eq!(
            sub.render(
                &RenderContext::default(),
                &sub_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
            "sub 0/0"
        );

        // tasks
        let tasks = TasksWidget;
        let mut tasks_inst = WidgetInstance::new(widget_ids::TASKS);
        assert_eq!(
            tasks
                .render(
                    &MockScenario::Working.build_context(),
                    &tasks_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "tasks:5"
        );
        tasks_inst
            .options
            .insert("show_artifacts".to_owned(), json!(true));
        assert_eq!(
            tasks
                .render(
                    &MockScenario::ToolConfirm.build_context(),
                    &tasks_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "tasks:3 art:2 pending:1"
        );
        assert!(
            tasks
                .render(
                    &zero_ctx,
                    &tasks_inst.clone().with_hide_when(vec![HideCondition::Zero]),
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );
        assert!(
            tasks
                .render(
                    &RenderContext::default(),
                    &tasks_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );

        // raw mode check on tasks
        let mut raw_tasks = WidgetInstance::new(widget_ids::TASKS);
        raw_tasks.raw = Some(true);
        assert_eq!(
            tasks
                .render(
                    &MockScenario::ToolConfirm.build_context(),
                    &raw_tasks,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "3 p:1"
        );

        // agent widget with explicit AgentPayload name only
        let name_only = RenderContext::new(
            StdinPayload {
                agent: Some(AgentPayload {
                    name: Some("reviewer".to_owned()),
                    ..AgentPayload::default()
                }),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );
        assert_eq!(
            act.render(
                &name_only,
                &WidgetInstance::new(widget_ids::ACTIVITY),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
            "reviewer"
        );
    }

    #[test]
    fn agent_widgets_configurable_labels_and_tool_confirmation_boundary() {
        let globals = GlobalConfig::default();
        let working = MockScenario::Working.build_context();
        let confirm = MockScenario::ToolConfirm.build_context();

        // Data widgets report supports_label = true; tool_confirmation stays false.
        assert!(AgentStateWidget.descriptor().capabilities.supports_label);
        assert!(ActivityWidget.descriptor().capabilities.supports_label);
        assert!(SubagentsWidget.descriptor().capabilities.supports_label);
        assert!(TasksWidget.descriptor().capabilities.supports_label);
        assert!(
            !ToolConfirmationWidget
                .descriptor()
                .capabilities
                .supports_label
        );

        // subagents default_label = "sub", custom override, explicit empty hide, raw suppression
        let sub_default = WidgetInstance::new(widget_ids::SUBAGENTS);
        assert_eq!(SubagentsWidget.default_label(&sub_default), "sub");
        assert_eq!(
            SubagentsWidget
                .render(
                    &working,
                    &sub_default.clone().with_label("agents"),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "agents 1/2 (2)"
        );
        assert_eq!(
            SubagentsWidget
                .render(
                    &working,
                    &sub_default.clone().with_label(""),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "1/2 (2)"
        );

        // agent_state, activity, tasks honor WidgetInstance.label
        assert_eq!(
            AgentStateWidget
                .render(
                    &working,
                    &WidgetInstance::new(widget_ids::AGENT_STATE).with_label("AG"),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "AG > WORKING"
        );
        assert_eq!(
            ActivityWidget
                .render(
                    &working,
                    &WidgetInstance::new(widget_ids::ACTIVITY).with_label("ACT"),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "ACT coder:edit_file 1/2 sub 5 tasks"
        );
        assert_eq!(
            TasksWidget
                .render(
                    &working,
                    &WidgetInstance::new(widget_ids::TASKS).with_label("T"),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "T tasks:5"
        );

        // tool_confirmation ignores WidgetInstance.label and keeps options.label under raw = true
        let mut tc_inst = WidgetInstance::new(widget_ids::TOOL_CONFIRMATION).with_label("IGNORED");
        tc_inst.options.insert("label".to_owned(), json!("APPROVE"));
        tc_inst.raw = Some(true);
        assert_eq!(
            ToolConfirmationWidget
                .render(&confirm, &tc_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "APPROVE (run_command)"
        );
    }

    #[test]
    fn subagents_widget_covers_all_modes_dim_parens_zero_stale_and_archived_hiding() {
        let widget = SubagentsWidget;
        let globals = GlobalConfig::default();
        let eval = RenderEvalOptions::default();

        assert!(
            widget
                .demand(&WidgetInstance::new(widget_ids::SUBAGENTS))
                .subagents_tracker
        );
        assert!(widget.descriptor().capabilities.supports_dim_parens);
        assert_eq!(SUBAGENT_MODES[0].value, "active_total_stale");

        let mut active_with_stale = RenderContext::new(
            StdinPayload {
                agent_state: Some("WORKING".to_owned()),
                subagents: vec![
                    SubagentPayload {
                        id: Some("s1".to_owned()),
                        role: Some("Planner".to_owned()),
                        state: Some("WORKING".to_owned()),
                        ..SubagentPayload::default()
                    },
                    SubagentPayload {
                        id: Some("s2".to_owned()),
                        role: Some("Verifier".to_owned()),
                        state: Some("DONE".to_owned()),
                        ..SubagentPayload::default()
                    },
                ],
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );
        active_with_stale.subagents_tracker = Some(SubagentsTrackerSnapshot {
            active: 1,
            total: 2,
            stale: 4,
        });

        let default_inst = WidgetInstance::new(widget_ids::SUBAGENTS);
        let default_out = widget.render(&active_with_stale, &default_inst, &globals, eval.clone());
        let seg = default_out.as_segment().expect("visible segment");
        assert_eq!(default_out.plain_text(), "sub 1/2 (4)");
        assert_eq!(seg.severity, Severity::Info);
        assert_eq!(
            seg.spans
                .iter()
                .map(|s| (s.role, s.text.as_str()))
                .collect::<Vec<_>>(),
            vec![
                (SpanRole::Label, "sub"),
                (SpanRole::Normal, " "),
                (SpanRole::Value, "1/2"),
                (SpanRole::Normal, " "),
                (SpanRole::Paren, "("),
                (SpanRole::Muted, "4"),
                (SpanRole::Paren, ")"),
            ]
        );

        for (mode, expected) in [
            ("active_total_stale", "sub 1/2 (4)"),
            ("active_total", "sub 1/2"),
            ("total", "sub 2"),
            ("active", "sub 1"),
            ("roles", "sub Planner, Verifier"),
        ] {
            let mut inst = default_inst.clone();
            inst.options.insert("mode".to_owned(), json!(mode));
            assert_eq!(
                widget
                    .render(&active_with_stale, &inst, &globals, eval.clone())
                    .plain_text(),
                expected,
                "mode={mode}"
            );
        }

        // Zero-stale omits parenthesized suffix cleanly.
        let mut zero_stale = active_with_stale.clone();
        zero_stale.subagents_tracker = Some(SubagentsTrackerSnapshot {
            active: 1,
            total: 2,
            stale: 0,
        });
        let zero_stale_out = widget.render(&zero_stale, &default_inst, &globals, eval.clone());
        assert_eq!(zero_stale_out.plain_text(), "sub 1/2");
        assert!(
            zero_stale_out
                .as_segment()
                .unwrap()
                .spans
                .iter()
                .all(|s| s.role != SpanRole::Paren && s.role != SpanRole::Muted)
        );

        // Archived state (0, 0, 4) stays visible in active_total_stale even with hide_when: zero/no_data/empty.
        let mut archived_only = RenderContext::new(
            StdinPayload {
                agent_state: Some("WORKING".to_owned()),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );
        archived_only.subagents_tracker = Some(SubagentsTrackerSnapshot {
            active: 0,
            total: 0,
            stale: 4,
        });

        let hide_all_zero_nodata = default_inst.clone().with_hide_when(vec![
            HideCondition::Zero,
            HideCondition::NoData,
            HideCondition::Empty,
        ]);
        let archived_out = widget.render(
            &archived_only,
            &hide_all_zero_nodata,
            &globals,
            eval.clone(),
        );
        assert_eq!(archived_out.plain_text(), "sub 0/0 (4)");
        assert_eq!(
            archived_out.as_segment().unwrap().severity,
            Severity::Normal
        );

        // Non-stale modes hide cleanly on (0, 0, 4) when configured with zero/no_data.
        for mode in ["active_total", "total", "active"] {
            let mut inst = hide_all_zero_nodata.clone();
            inst.options.insert("mode".to_owned(), json!(mode));
            assert!(
                widget
                    .render(&archived_only, &inst, &globals, eval.clone())
                    .is_hidden(),
                "mode={mode} should hide on (0, 0, 4)"
            );
        }

        // (0, 0, 0) hides cleanly under zero/no_data/empty in default active_total_stale mode.
        let mut all_zero = archived_only;
        all_zero.subagents_tracker = Some(SubagentsTrackerSnapshot {
            active: 0,
            total: 0,
            stale: 0,
        });
        assert!(
            widget
                .render(&all_zero, &hide_all_zero_nodata, &globals, eval)
                .is_hidden()
        );
    }
}
