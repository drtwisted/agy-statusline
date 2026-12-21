//! Control mode widgets: `modes`, `cycle_mode`, `sandbox`, and `vim_mode` (`A10`).

use crate::config::{GlobalConfig, HideCondition, WidgetInstance, widget_ids};
use crate::ingest::{RenderContext, SandboxPayload, VimPayload};
use crate::widgets::catalog::{clean_non_empty, push_icon_prefix, push_label_prefix};
use crate::widgets::contract::{
    OutputSpan, RenderEvalOptions, RenderedSegment, Severity, Widget, WidgetCapabilities,
    WidgetCategory, WidgetDescriptor, WidgetOutput, effective_raw,
};
use crate::widgets::hide::{HideSignals, should_hide};
use crate::widgets::options::{
    EnumVariant, ICON_OPTION, OptionBag, OptionDefault, OptionDescriptor, OptionKind,
};
use crate::widgets::registry::WidgetRegistry;

pub(crate) fn register(registry: &mut WidgetRegistry) {
    registry
        .register(ModesWidget)
        .expect("modes ID must be unique");
    registry
        .register(CycleModeWidget)
        .expect("cycle_mode ID must be unique");
    registry
        .register(SandboxWidget)
        .expect("sandbox ID must be unique");
    registry
        .register(VimModeWidget)
        .expect("vim_mode ID must be unique");
}

static MODE_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::DefaultValue,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

// ---------------------------------------------------------------------------
// modes (composite)
// ---------------------------------------------------------------------------

static MODE_PARTS: &[EnumVariant] = &[
    EnumVariant {
        value: "cycle_mode",
        label: "Cycle Mode",
        description: "Include the active agent cycle/approval mode.",
    },
    EnumVariant {
        value: "sandbox",
        label: "Sandbox",
        description: "Include the active sandbox policy.",
    },
    EnumVariant {
        value: "vim",
        label: "Vim Mode",
        description: "Include the active Vim editing mode when enabled.",
    },
];

static MODES_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "parts",
        label: "Parts",
        description: "Ordered mode indicators included in the composite pill.",
        kind: OptionKind::MultiSelect {
            variants: MODE_PARTS,
        },
        default: OptionDefault::TextList(&["cycle_mode", "sandbox", "vim"]),
    },
    OptionDescriptor {
        key: "hide_default_cycle",
        label: "Hide Default Cycle Mode",
        description: "Omit cycle_mode when set to the default 'auto' mode.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(false),
    },
];

static MODES_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::MODES,
    display_name: "Modes",
    description: "Combined control pill for cycle mode, sandbox policy, and Vim mode.",
    category: WidgetCategory::ModesControl,
    keywords: &["modes", "cycle", "sandbox", "vim", "control", "flags"],
    options: MODES_OPTIONS,
    supported_hide_conditions: MODE_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        ..WidgetCapabilities::NONE
    },
};

/// Composite control mode summary widget (`A10`).
pub struct ModesWidget;

impl Widget for ModesWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &MODES_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f1de}")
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
        let parts = bag.get_multi_select(
            "parts",
            &["cycle_mode", "sandbox", "vim"],
            &["cycle_mode", "sandbox", "vim"],
        );
        let hide_default_cycle = bag.get_bool("hide_default_cycle", false);

        let cycle = clean_non_empty(ctx.payload.cycle_mode.as_deref());
        let sandbox = clean_non_empty(
            ctx.payload
                .sandbox
                .as_ref()
                .and_then(SandboxPayload::as_str),
        );
        let vim_enabled = is_vim_enabled(ctx.payload.vim.as_ref());
        let vim_mode = clean_non_empty(ctx.payload.vim.as_ref().and_then(|v| v.mode.as_deref()));

        let mut tokens = Vec::new();
        for part in &parts {
            match part.as_str() {
                "cycle_mode" => {
                    if let Some(ref mode) = cycle
                        && !(hide_default_cycle && mode.eq_ignore_ascii_case("auto"))
                    {
                        tokens.push(mode.clone());
                    }
                }
                "sandbox" => {
                    if let Some(ref sb) = sandbox {
                        tokens.push(format_sandbox(sb, true));
                    }
                }
                "vim" if vim_enabled => {
                    let mode_label = vim_mode
                        .as_deref()
                        .map_or_else(|| "NORMAL".to_owned(), str::to_ascii_uppercase);
                    if raw_mode {
                        tokens.push(mode_label);
                    } else {
                        tokens.push(format!("vim:{mode_label}"));
                    }
                }
                _ => {}
            }
        }

        let is_cycle_default = cycle
            .as_deref()
            .is_none_or(|c| c.eq_ignore_ascii_case("auto"));
        let is_sandbox_default = is_default_sandbox(sandbox.as_deref());

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = cycle.is_none() && sandbox.is_none() && ctx.payload.vim.is_none();
        signals.is_empty = tokens.is_empty();
        signals.is_default_value = is_cycle_default && is_sandbox_default && !vim_enabled;

        if should_hide(&instance.hide_when, signals, eval.clone()) || tokens.is_empty() {
            return WidgetOutput::Hidden;
        }

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);
        spans.push(OutputSpan::value(tokens.join(" ")));

        let severity = if sandbox.as_deref().is_some_and(is_unrestricted_sandbox) {
            Severity::Warning
        } else if vim_enabled
            || cycle
                .as_deref()
                .is_some_and(|c| !c.eq_ignore_ascii_case("auto"))
        {
            Severity::Info
        } else {
            Severity::Normal
        };

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(severity))
    }
}

// ---------------------------------------------------------------------------
// cycle_mode
// ---------------------------------------------------------------------------

static CYCLE_MODE_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "uppercase",
        label: "Uppercase",
        description: "Render the cycle mode label in uppercase.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(false),
    },
];

static CYCLE_MODE_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::CYCLE_MODE,
    display_name: "Cycle Mode",
    description: "Displays the active agent cycle/approval mode (auto, plan, ask, manual).",
    category: WidgetCategory::ModesControl,
    keywords: &["cycle", "mode", "approval", "auto", "plan", "ask", "manual"],
    options: CYCLE_MODE_OPTIONS,
    supported_hide_conditions: MODE_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        ..WidgetCapabilities::NONE
    },
};

/// Standalone cycle/approval mode widget (`A10`).
pub struct CycleModeWidget;

impl Widget for CycleModeWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &CYCLE_MODE_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f021}")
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
        let uppercase = bag.get_bool("uppercase", false);
        let cycle = clean_non_empty(ctx.payload.cycle_mode.as_deref());

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = cycle.is_none();
        signals.is_empty = cycle.is_none();
        signals.is_default_value = cycle
            .as_deref()
            .is_some_and(|c| c.eq_ignore_ascii_case("auto"));

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(mode) = cycle else {
            return WidgetOutput::Hidden;
        };

        let display = if uppercase {
            mode.to_ascii_uppercase()
        } else {
            mode.clone()
        };
        let severity = if mode.eq_ignore_ascii_case("auto") {
            Severity::Normal
        } else {
            Severity::Info
        };

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);
        spans.push(OutputSpan::value(display));
        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(severity))
    }
}

// ---------------------------------------------------------------------------
// sandbox
// ---------------------------------------------------------------------------

static SANDBOX_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "short",
        label: "Short Form",
        description: "Abbreviate standard sandbox policies (ws-write, ro).",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
];

static SANDBOX_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::SANDBOX,
    display_name: "Sandbox",
    description: "Displays the active sandbox policy (workspace-write, read-only).",
    category: WidgetCategory::ModesControl,
    keywords: &[
        "sandbox",
        "policy",
        "permissions",
        "read-only",
        "workspace-write",
    ],
    options: SANDBOX_OPTIONS,
    supported_hide_conditions: MODE_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        ..WidgetCapabilities::NONE
    },
};

/// Standalone sandbox policy widget (`A10`).
pub struct SandboxWidget;

impl Widget for SandboxWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &SANDBOX_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f132}")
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
        let short = bag.get_bool("short", true);
        let sandbox = clean_non_empty(
            ctx.payload
                .sandbox
                .as_ref()
                .and_then(SandboxPayload::as_str),
        );

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = sandbox.is_none();
        signals.is_empty = sandbox.is_none();
        signals.is_default_value = is_default_sandbox(sandbox.as_deref());

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(sb) = sandbox else {
            return WidgetOutput::Hidden;
        };

        let display = format_sandbox(&sb, short);
        let severity = if is_unrestricted_sandbox(&sb) {
            Severity::Warning
        } else if sb.eq_ignore_ascii_case("read-only") {
            Severity::Info
        } else {
            Severity::Normal
        };

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);
        spans.push(OutputSpan::value(display));
        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(severity))
    }
}

// ---------------------------------------------------------------------------
// vim_mode
// ---------------------------------------------------------------------------

static VIM_MODE_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "short",
        label: "Short Form",
        description: "Abbreviate Vim modes to single letters (N, I, V, C, R).",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(false),
    },
];

static VIM_MODE_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::VIM_MODE,
    display_name: "Vim Mode",
    description: "Displays the active Vim keybinding mode when Vim editing is enabled.",
    category: WidgetCategory::ModesControl,
    keywords: &["vim", "vi", "normal", "insert", "visual", "keybinding"],
    options: VIM_MODE_OPTIONS,
    supported_hide_conditions: MODE_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        ..WidgetCapabilities::NONE
    },
};

/// Standalone Vim keybinding mode widget (`A10`).
pub struct VimModeWidget;

impl Widget for VimModeWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &VIM_MODE_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{e62b}")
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
        let short = bag.get_bool("short", false);

        let enabled = is_vim_enabled(ctx.payload.vim.as_ref());
        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = ctx.payload.vim.is_none();

        if !enabled {
            signals.is_default_value = true;
            signals.is_empty = true;
            let _ = should_hide(&instance.hide_when, signals, eval);
            return WidgetOutput::Hidden;
        }

        let mode_upper = clean_non_empty(ctx.payload.vim.as_ref().and_then(|v| v.mode.as_deref()))
            .map_or_else(|| "NORMAL".to_owned(), |m| m.to_ascii_uppercase());

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }

        let display = if short {
            short_vim_mode(&mode_upper)
        } else {
            mode_upper.clone()
        };

        let severity = match mode_upper.as_str() {
            "NORMAL" => Severity::Info,
            "INSERT" => Severity::Success,
            "VISUAL" | "V-LINE" | "V-BLOCK" | "REPLACE" => Severity::Warning,
            _ => Severity::Normal,
        };

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);
        spans.push(OutputSpan::value(display));
        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(severity))
    }
}

fn is_vim_enabled(vim: Option<&VimPayload>) -> bool {
    let Some(vim) = vim else {
        return false;
    };
    match vim.enabled {
        Some(false) => false,
        Some(true) => true,
        None => clean_non_empty(vim.mode.as_deref()).is_some(),
    }
}

fn is_default_sandbox(raw: Option<&str>) -> bool {
    raw.is_none_or(|s| {
        s.eq_ignore_ascii_case("workspace-write")
            || s.eq_ignore_ascii_case("off")
            || s.eq_ignore_ascii_case("disabled")
    })
}

fn format_sandbox(raw: &str, short: bool) -> String {
    if !short {
        return raw.to_owned();
    }
    match raw.to_ascii_lowercase().as_str() {
        "workspace-write" => "ws-write".to_owned(),
        "read-only" => "ro".to_owned(),
        "danger-full-access" | "full-access" | "unrestricted" => "full".to_owned(),
        "disabled" | "off" => "off".to_owned(),
        "enabled" | "on" => "on".to_owned(),
        _ => raw.to_owned(),
    }
}

fn is_unrestricted_sandbox(raw: &str) -> bool {
    matches!(
        raw.to_ascii_lowercase().as_str(),
        "danger-full-access" | "full-access" | "unrestricted"
    )
}

fn short_vim_mode(mode_upper: &str) -> String {
    match mode_upper {
        "NORMAL" => "N".to_owned(),
        "INSERT" => "I".to_owned(),
        "VISUAL" => "V".to_owned(),
        "V-LINE" => "VL".to_owned(),
        "V-BLOCK" => "VB".to_owned(),
        "COMMAND" => "C".to_owned(),
        "REPLACE" => "R".to_owned(),
        other => other.chars().take(1).collect(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::ingest::{PayloadDecodeStatus, StdinPayload, VimPayload};
    use crate::widgets::MockScenario;

    #[test]
    fn vim_mode_hides_when_disabled_and_renders_full_or_short_when_enabled() {
        let widget = VimModeWidget;
        let globals = GlobalConfig::default();
        let inst = WidgetInstance::new(widget_ids::VIM_MODE);

        assert!(
            widget
                .render(
                    &MockScenario::Idle.build_context(),
                    &inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );
        assert!(
            widget
                .render(
                    &RenderContext::default(),
                    &inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );

        let working = MockScenario::Working.build_context();
        let out = widget.render(&working, &inst, &globals, RenderEvalOptions::default());
        assert_eq!(out.plain_text(), "NORMAL");
        assert_eq!(out.as_segment().unwrap().severity, Severity::Info);

        let mut short_inst = inst;
        short_inst.options.insert("short".to_owned(), json!(true));
        assert_eq!(
            widget
                .render(
                    &working,
                    &short_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "N"
        );
        assert_eq!(
            widget
                .render(
                    &MockScenario::ToolConfirm.build_context(),
                    &short_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "I"
        );
    }

    #[test]
    fn cycle_mode_and_sandbox_handle_defaults_short_forms_and_hiding() {
        let globals = GlobalConfig::default();
        let cycle = CycleModeWidget;
        let sandbox = SandboxWidget;

        let idle = MockScenario::Idle.build_context();
        let confirm = MockScenario::ToolConfirm.build_context();

        let cycle_inst = WidgetInstance::new(widget_ids::CYCLE_MODE);
        assert_eq!(
            cycle
                .render(&idle, &cycle_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "auto"
        );
        assert!(
            cycle
                .render(
                    &idle,
                    &cycle_inst
                        .clone()
                        .with_hide_when(vec![HideCondition::DefaultValue]),
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );
        assert_eq!(
            cycle
                .render(
                    &confirm,
                    &cycle_inst
                        .clone()
                        .with_hide_when(vec![HideCondition::DefaultValue]),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "ask"
        );

        let mut upper_cycle = cycle_inst;
        upper_cycle
            .options
            .insert("uppercase".to_owned(), json!(true));
        assert_eq!(
            cycle
                .render(
                    &confirm,
                    &upper_cycle,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "ASK"
        );

        let sb_inst = WidgetInstance::new(widget_ids::SANDBOX);
        assert_eq!(
            sandbox
                .render(&idle, &sb_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "ws-write"
        );
        assert!(
            sandbox
                .render(
                    &idle,
                    &sb_inst
                        .clone()
                        .with_hide_when(vec![HideCondition::DefaultValue]),
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );
        assert_eq!(
            sandbox
                .render(&confirm, &sb_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "ro"
        );

        let mut full_sb = sb_inst;
        full_sb.options.insert("short".to_owned(), json!(false));
        assert_eq!(
            sandbox
                .render(&confirm, &full_sb, &globals, RenderEvalOptions::default())
                .plain_text(),
            "read-only"
        );

        let danger_ctx = RenderContext::new(
            StdinPayload {
                sandbox: Some(SandboxPayload::from_mode("danger-full-access")),
                vim: Some(VimPayload {
                    enabled: Some(true),
                    mode: Some("VISUAL".to_owned()),
                    ..VimPayload::default()
                }),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );
        assert_eq!(
            sandbox
                .render(
                    &danger_ctx,
                    &WidgetInstance::new(widget_ids::SANDBOX),
                    &globals,
                    RenderEvalOptions::default()
                )
                .as_segment()
                .unwrap()
                .severity,
            Severity::Warning
        );
    }

    #[test]
    fn modes_composite_supports_parts_selection_hide_default_cycle_and_raw() {
        let widget = ModesWidget;
        let globals = GlobalConfig::default();
        let idle = MockScenario::Idle.build_context();
        let working = MockScenario::Working.build_context();

        let inst = WidgetInstance::new(widget_ids::MODES);
        assert_eq!(
            widget
                .render(&idle, &inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "auto ws-write"
        );
        assert_eq!(
            widget
                .render(&working, &inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "auto ws-write vim:NORMAL"
        );

        let mut filtered = inst.clone();
        filtered
            .options
            .insert("parts".to_owned(), json!(["vim", "sandbox"]));
        filtered.raw = Some(true);
        filtered.options.insert("icon".to_owned(), json!("⚙"));
        assert_eq!(
            widget
                .render(&working, &filtered, &globals, RenderEvalOptions::default())
                .plain_text(),
            "NORMAL ws-write"
        );

        let mut hide_auto = inst.clone();
        hide_auto
            .options
            .insert("hide_default_cycle".to_owned(), json!(true));
        hide_auto
            .options
            .insert("parts".to_owned(), json!(["cycle_mode"]));
        assert!(
            widget
                .render(&idle, &hide_auto, &globals, RenderEvalOptions::default())
                .is_hidden()
        );
        assert!(
            widget
                .render(
                    &RenderContext::default(),
                    &inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );
    }

    #[test]
    fn sandbox_object_and_vim_omitted_enabled_render_cleanly() {
        let globals = GlobalConfig::default();
        let sandbox = SandboxWidget;
        let vim = VimModeWidget;
        let modes = ModesWidget;

        let live_ctx = RenderContext::new(
            StdinPayload {
                cycle_mode: Some("auto".to_owned()),
                sandbox: Some(SandboxPayload::Object(
                    crate::ingest::SandboxObjectPayload {
                        enabled: Some(false),
                        ..Default::default()
                    },
                )),
                vim: Some(VimPayload {
                    enabled: None,
                    mode: Some("NORMAL".to_owned()),
                    ..VimPayload::default()
                }),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );

        let sb_inst = WidgetInstance::new(widget_ids::SANDBOX);
        let sb_out = sandbox.render(&live_ctx, &sb_inst, &globals, RenderEvalOptions::default());
        assert_eq!(sb_out.plain_text(), "off");
        assert_eq!(sb_out.as_segment().unwrap().severity, Severity::Normal);
        assert!(
            sandbox
                .render(
                    &live_ctx,
                    &sb_inst.with_hide_when(vec![HideCondition::DefaultValue]),
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );

        let vim_inst = WidgetInstance::new(widget_ids::VIM_MODE);
        assert_eq!(
            vim.render(&live_ctx, &vim_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "NORMAL"
        );

        let modes_inst = WidgetInstance::new(widget_ids::MODES);
        assert_eq!(
            modes
                .render(
                    &live_ctx,
                    &modes_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "auto off vim:NORMAL"
        );

        // Explicit enabled: false still hides even when mode is present.
        let explicit_disabled_vim = RenderContext::new(
            StdinPayload {
                vim: Some(VimPayload {
                    enabled: Some(false),
                    mode: Some("NORMAL".to_owned()),
                    ..VimPayload::default()
                }),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );
        assert!(
            vim.render(
                &explicit_disabled_vim,
                &vim_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .is_hidden()
        );
    }

    #[test]
    fn modes_widgets_support_configurable_labels_and_raw_suppression() {
        let globals = GlobalConfig::default();
        let working = MockScenario::Working.build_context();

        for (widget, id, label, expected) in [
            (
                &ModesWidget as &dyn Widget,
                widget_ids::MODES,
                "mode",
                "mode auto ws-write vim:NORMAL",
            ),
            (
                &CycleModeWidget as &dyn Widget,
                widget_ids::CYCLE_MODE,
                "cyc",
                "cyc auto",
            ),
            (
                &SandboxWidget as &dyn Widget,
                widget_ids::SANDBOX,
                "sb",
                "sb ws-write",
            ),
            (
                &VimModeWidget as &dyn Widget,
                widget_ids::VIM_MODE,
                "vim",
                "vim NORMAL",
            ),
        ] {
            assert!(widget.descriptor().capabilities.supports_label);
            let inst = WidgetInstance::new(id).with_label(label);
            assert_eq!(
                widget
                    .render(&working, &inst, &globals, RenderEvalOptions::default())
                    .plain_text(),
                expected
            );
            let mut raw_inst = inst.clone();
            raw_inst.raw = Some(true);
            assert!(
                !widget
                    .render(&working, &raw_inst, &globals, RenderEvalOptions::default())
                    .plain_text()
                    .starts_with(label)
            );
        }
    }
}
