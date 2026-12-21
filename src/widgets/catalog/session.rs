//! Session identity, account, CLI version, and transcript clock widgets (`A11`, `B1`).

use crate::config::{GlobalConfig, HideCondition, WidgetInstance, widget_ids};
use crate::ingest::{DataDemand, RenderContext, TranscriptStart};
use crate::widgets::catalog::{
    clean_non_empty, has_explicit_label_override, push_icon_prefix, push_label_prefix,
    take_graphemes, truncate_graphemes_ellipsis,
};
use crate::widgets::contract::{
    OutputSpan, RenderEvalOptions, RenderedSegment, Severity, Widget, WidgetCapabilities,
    WidgetCategory, WidgetDescriptor, WidgetOutput, effective_raw,
};
use crate::widgets::format::format_duration_secs;
use crate::widgets::hide::{HideSignals, should_hide};
use crate::widgets::options::{
    EnumVariant, ICON_OPTION, OptionBag, OptionDefault, OptionDescriptor, OptionKind,
};
use crate::widgets::registry::WidgetRegistry;

pub(crate) fn register(registry: &mut WidgetRegistry) {
    registry
        .register(ConversationTitleWidget)
        .expect("conversation_title ID must be unique");
    registry
        .register(AccountWidget)
        .expect("account ID must be unique");
    registry
        .register(CliVersionWidget)
        .expect("cli_version ID must be unique");
    registry
        .register(SessionInfoWidget)
        .expect("session_info ID must be unique");
    registry
        .register(SessionClockWidget)
        .expect("session_clock ID must be unique");
}

static SESSION_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

// ---------------------------------------------------------------------------
// conversation_title
// ---------------------------------------------------------------------------

static CONVERSATION_TITLE_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "max_chars",
        label: "Max Graphemes",
        description: "Maximum grapheme clusters before truncating with '...'.",
        kind: OptionKind::Int {
            min: 4,
            max: 120,
            step: 4,
        },
        default: OptionDefault::Int(40),
    },
];

static CONVERSATION_TITLE_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::CONVERSATION_TITLE,
    display_name: "Conversation Title",
    description: "Displays the active conversation title with Unicode-safe truncation.",
    category: WidgetCategory::SessionIdentity,
    keywords: &["conversation", "title", "chat", "name", "topic"],
    options: CONVERSATION_TITLE_OPTIONS,
    supported_hide_conditions: SESSION_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        ..WidgetCapabilities::NONE
    },
};

/// Active conversation title widget (`A11`).
pub struct ConversationTitleWidget;

impl Widget for ConversationTitleWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &CONVERSATION_TITLE_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f075}")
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
        let title = clean_non_empty(ctx.payload.conversation_title.as_deref());

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = title.is_none();
        signals.is_empty = title.is_none();

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(clean_title) = title else {
            return WidgetOutput::Hidden;
        };

        let max_chars = usize::try_from(bag.get_int("max_chars", 4, 120, 40)).unwrap_or(40);
        let truncated = truncate_graphemes_ellipsis(&clean_title, max_chars);

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);
        spans.push(OutputSpan::value(truncated));
        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(Severity::Normal))
    }
}

// ---------------------------------------------------------------------------
// account
// ---------------------------------------------------------------------------

static ACCOUNT_DISPLAY_VARIANTS: &[EnumVariant] = &[
    EnumVariant {
        value: "both",
        label: "Email & Plan",
        description: "Show both email and plan tier when available.",
    },
    EnumVariant {
        value: "email",
        label: "Email",
        description: "Show the full authenticated email address.",
    },
    EnumVariant {
        value: "plan",
        label: "Plan Tier",
        description: "Show only the account subscription plan tier.",
    },
    EnumVariant {
        value: "username",
        label: "Username",
        description: "Show the local-part before '@' from email.",
    },
];

static ACCOUNT_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "display",
        label: "Display Mode",
        description: "Choose whether to show email, plan tier, username, or both.",
        kind: OptionKind::Enum {
            variants: ACCOUNT_DISPLAY_VARIANTS,
        },
        default: OptionDefault::Text("both"),
    },
];

static ACCOUNT_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::ACCOUNT,
    display_name: "Account",
    description: "Displays authenticated email, username, and/or subscription plan tier.",
    category: WidgetCategory::SessionIdentity,
    keywords: &["account", "email", "user", "plan", "tier", "subscription"],
    options: ACCOUNT_OPTIONS,
    supported_hide_conditions: SESSION_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_dim_parens: true,
        ..WidgetCapabilities::NONE
    },
};

/// Authenticated account email and plan tier widget (`A11`).
pub struct AccountWidget;

impl Widget for AccountWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &ACCOUNT_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f007}")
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
        let display = bag.get_enum("display", &["both", "email", "plan", "username"], "both");

        let email = clean_non_empty(ctx.payload.email.as_deref());
        let plan = clean_non_empty(ctx.payload.plan_tier.as_deref());
        let username = email
            .as_deref()
            .and_then(|e| e.split('@').next())
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .map(str::to_owned);

        let missing = match display {
            "email" => email.is_none(),
            "plan" => plan.is_none(),
            "username" => username.is_none(),
            _ => email.is_none() && plan.is_none(),
        };

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = missing;
        signals.is_empty = missing;

        if should_hide(&instance.hide_when, signals, eval.clone()) || missing {
            return WidgetOutput::Hidden;
        }

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);

        match display {
            "email" => {
                if let Some(e) = email {
                    spans.push(OutputSpan::value(e));
                }
            }
            "plan" => {
                if let Some(p) = plan {
                    spans.push(OutputSpan::value(p));
                }
            }
            "username" => {
                if let Some(u) = username {
                    spans.push(OutputSpan::value(u));
                }
            }
            _ => match (email, plan) {
                (Some(e), Some(p)) => {
                    spans.push(OutputSpan::value(e));
                    spans.push(OutputSpan::paren(format!(" ({p})")));
                }
                (Some(e), None) => spans.push(OutputSpan::value(e)),
                (None, Some(p)) => spans.push(OutputSpan::value(p)),
                (None, None) => return WidgetOutput::Hidden,
            },
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(Severity::Normal))
    }
}

// ---------------------------------------------------------------------------
// cli_version
// ---------------------------------------------------------------------------

static CLI_VERSION_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "show_product",
        label: "Show Product Name",
        description: "Prepend the product identifier (e.g., antigravity-cli) before the version.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(false),
    },
    OptionDescriptor {
        key: "prefix",
        label: "Version Prefix",
        description: "Prefix inserted before the version number (e.g., 'v').",
        kind: OptionKind::Text {
            placeholder: "v",
            max_len: Some(16),
        },
        default: OptionDefault::Text("v"),
    },
];

static CLI_VERSION_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::CLI_VERSION,
    display_name: "CLI Version",
    description: "Displays the Antigravity CLI version and optional product name.",
    category: WidgetCategory::SessionIdentity,
    keywords: &["cli", "version", "product", "antigravity", "release"],
    options: CLI_VERSION_OPTIONS,
    supported_hide_conditions: SESSION_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        ..WidgetCapabilities::NONE
    },
};

/// Antigravity CLI version and product widget (`A11`).
pub struct CliVersionWidget;

impl Widget for CliVersionWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &CLI_VERSION_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f02b}")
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
        let version = clean_non_empty(ctx.payload.version.as_deref());
        let product = clean_non_empty(ctx.payload.product.as_deref());

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = version.is_none();
        signals.is_empty = version.is_none();

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(ver) = version else {
            return WidgetOutput::Hidden;
        };

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);

        if !raw_mode
            && !has_explicit_label_override(instance)
            && bag.get_bool("show_product", false)
            && let Some(prod) = product
        {
            spans.push(OutputSpan::label(prod));
            spans.push(OutputSpan::normal(" "));
        }

        let value = if raw_mode {
            ver
        } else {
            let prefix = clean_non_empty(Some(bag.get_str("prefix", "v"))).unwrap_or_default();
            if prefix.is_empty() || ver.starts_with(&prefix) {
                ver
            } else {
                format!("{prefix}{ver}")
            }
        };
        spans.push(OutputSpan::value(value));

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(Severity::Normal))
    }
}

// ---------------------------------------------------------------------------
// session_info
// ---------------------------------------------------------------------------

static SESSION_INFO_FIELDS: &[EnumVariant] = &[
    EnumVariant {
        value: "session_id",
        label: "Session ID",
        description: "Display truncated session_id.",
    },
    EnumVariant {
        value: "conversation_id",
        label: "Conversation ID",
        description: "Display truncated conversation_id.",
    },
    EnumVariant {
        value: "conversation_title",
        label: "Conversation Title",
        description: "Display conversation_title.",
    },
    EnumVariant {
        value: "email",
        label: "Email",
        description: "Display authenticated email.",
    },
    EnumVariant {
        value: "plan_tier",
        label: "Plan Tier",
        description: "Display subscription plan_tier.",
    },
    EnumVariant {
        value: "version",
        label: "CLI Version",
        description: "Display CLI version.",
    },
    EnumVariant {
        value: "combined",
        label: "Combined",
        description: "Display session_id, title, and plan_tier combined.",
    },
];

static SESSION_INFO_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "field",
        label: "Field",
        description: "Select which session metadata field to surface.",
        kind: OptionKind::Enum {
            variants: SESSION_INFO_FIELDS,
        },
        default: OptionDefault::Text("session_id"),
    },
    OptionDescriptor {
        key: "id_chars",
        label: "ID Max Chars",
        description: "Maximum graphemes displayed for session or conversation IDs.",
        kind: OptionKind::Int {
            min: 4,
            max: 64,
            step: 2,
        },
        default: OptionDefault::Int(12),
    },
];

static SESSION_INFO_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::SESSION_INFO,
    display_name: "Session Info",
    description: "Configurable selector over session ID, conversation ID, title, account, or version.",
    category: WidgetCategory::SessionIdentity,
    keywords: &["session", "conversation", "id", "metadata", "info"],
    options: SESSION_INFO_OPTIONS,
    supported_hide_conditions: SESSION_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        ..WidgetCapabilities::NONE
    },
};

/// Configurable session metadata selector widget (`A11`).
pub struct SessionInfoWidget;

impl Widget for SessionInfoWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &SESSION_INFO_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f120}")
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
        let field = bag.get_enum(
            "field",
            &[
                "session_id",
                "conversation_id",
                "conversation_title",
                "email",
                "plan_tier",
                "version",
                "combined",
            ],
            "session_id",
        );
        let id_chars = usize::try_from(bag.get_int("id_chars", 4, 64, 12)).unwrap_or(12);

        let session_id = clean_non_empty(ctx.payload.session_id.as_deref())
            .map(|s| take_graphemes(&s, id_chars));
        let conversation_id = clean_non_empty(ctx.payload.conversation_id.as_deref())
            .map(|s| take_graphemes(&s, id_chars));
        let title = clean_non_empty(ctx.payload.conversation_title.as_deref())
            .map(|t| truncate_graphemes_ellipsis(&t, 40));
        let email = clean_non_empty(ctx.payload.email.as_deref());
        let plan_tier = clean_non_empty(ctx.payload.plan_tier.as_deref());
        let version = clean_non_empty(ctx.payload.version.as_deref());

        let selected = match field {
            "conversation_id" => conversation_id,
            "conversation_title" => title,
            "email" => email,
            "plan_tier" => plan_tier,
            "version" => version,
            "combined" => {
                let parts: Vec<String> = [session_id, title, plan_tier]
                    .into_iter()
                    .flatten()
                    .collect();
                if parts.is_empty() {
                    None
                } else {
                    Some(parts.join(" | "))
                }
            }
            _ => session_id,
        };

        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = selected.is_none();
        signals.is_empty = selected.is_none();

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(value) = selected else {
            return WidgetOutput::Hidden;
        };

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);
        spans.push(OutputSpan::value(value));
        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(Severity::Normal))
    }
}

// ---------------------------------------------------------------------------
// session_clock
// ---------------------------------------------------------------------------

static SESSION_CLOCK_OPTIONS: &[OptionDescriptor] = &[ICON_OPTION];

static SESSION_CLOCK_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::Zero,
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static SESSION_CLOCK_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::SESSION_CLOCK,
    display_name: "Session Clock",
    description: "Displays elapsed session duration from the transcript's line-1 start timestamp.",
    category: WidgetCategory::SessionIdentity,
    keywords: &[
        "clock",
        "duration",
        "elapsed",
        "time",
        "session",
        "transcript",
    ],
    options: SESSION_CLOCK_OPTIONS,
    supported_hide_conditions: SESSION_CLOCK_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        ..WidgetCapabilities::NONE
    },
};

/// Elapsed session duration widget backed by `B1` (`TranscriptStart`) (`B1`).
pub struct SessionClockWidget;

impl Widget for SessionClockWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &SESSION_CLOCK_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f017}")
    }

    fn demand(&self, _instance: &WidgetInstance) -> DataDemand {
        DataDemand {
            transcript_start: true,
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
        let raw_mode = effective_raw(instance, globals);

        let mut signals = HideSignals::from_context(ctx);

        let created_at = match &ctx.transcript_start {
            TranscriptStart::Available {
                created_at_epoch_ms,
                ..
            } => *created_at_epoch_ms,
            TranscriptStart::Pending | TranscriptStart::Invalid { .. } => {
                signals.no_data = true;
                signals.is_empty = true;
                let _ = should_hide(&instance.hide_when, signals, eval.clone());
                return WidgetOutput::Hidden;
            }
        };

        let elapsed_secs = ctx.now_epoch_ms.saturating_sub(created_at) / 1_000;
        signals.is_zero = elapsed_secs == 0;
        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);
        spans.push(OutputSpan::value(format_duration_secs(elapsed_secs)));

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(Severity::Normal))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::ingest::{PayloadDecodeStatus, StdinPayload};
    use crate::widgets::{MOCK_NOW_EPOCH_MS, MockScenario};

    #[test]
    fn session_clock_demands_transcript_start_and_formats_all_states() {
        let widget = SessionClockWidget;
        let inst = WidgetInstance::new(widget_ids::SESSION_CLOCK);
        let globals = GlobalConfig::default();

        assert!(widget.demand(&inst).transcript_start);

        // Available: MOCK_NOW_EPOCH_MS - 1_797_070_920_000 = 480_000 ms = 480s = 8m
        let idle = MockScenario::Idle.build_context();
        assert_eq!(
            widget
                .render(&idle, &inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "8m"
        );

        // Clock skew (created_at > now_epoch_ms) saturates cleanly to 0s and triggers HideCondition::Zero.
        let mut skew_ctx = RenderContext::new(
            StdinPayload::default(),
            PayloadDecodeStatus::Valid,
            1_000_000,
        );
        skew_ctx.transcript_start = TranscriptStart::Available {
            created_at_epoch_ms: 2_000_000,
            raw: "2026-12-12T10:35:00Z".to_owned(),
        };
        assert_eq!(
            widget
                .render(&skew_ctx, &inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "0s"
        );
        assert!(
            widget
                .render(
                    &skew_ctx,
                    &inst.clone().with_hide_when(vec![HideCondition::Zero]),
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );

        // Pending and Invalid degrade cleanly to Hidden.
        let pending_ctx = RenderContext::new(
            StdinPayload::default(),
            PayloadDecodeStatus::Valid,
            MOCK_NOW_EPOCH_MS,
        );
        assert!(
            widget
                .render(&pending_ctx, &inst, &globals, RenderEvalOptions::default())
                .is_hidden()
        );

        let mut invalid_ctx = pending_ctx;
        invalid_ctx.transcript_start = TranscriptStart::Invalid {
            reason: "bad line 1".to_owned(),
        };
        assert!(
            widget
                .render(&invalid_ctx, &inst, &globals, RenderEvalOptions::default())
                .is_hidden()
        );

        // Label and icon omitted in raw mode.
        let mut labeled = inst;
        labeled.options.insert("icon".to_owned(), json!("⏱"));
        labeled.options.insert("label".to_owned(), json!("up"));
        assert_eq!(
            widget
                .render(&idle, &labeled, &globals, RenderEvalOptions::default())
                .plain_text(),
            "⏱ up 8m"
        );
        labeled.raw = Some(true);
        assert_eq!(
            widget
                .render(&idle, &labeled, &globals, RenderEvalOptions::default())
                .plain_text(),
            "8m"
        );
    }

    #[test]
    fn conversation_title_truncates_safely_on_unicode_grapheme_boundaries() {
        let widget = ConversationTitleWidget;
        let globals = GlobalConfig::default();
        let mut inst = WidgetInstance::new(widget_ids::CONVERSATION_TITLE);
        inst.options.insert("max_chars".to_owned(), json!(10));

        let ctx = RenderContext::new(
            StdinPayload {
                conversation_title: Some("👩🏽‍💻 Fix café\u{0301} layout 🚀✨".to_owned()),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            MOCK_NOW_EPOCH_MS,
        );
        let out = widget.render(&ctx, &inst, &globals, RenderEvalOptions::default());
        assert_eq!(out.plain_text(), "👩🏽‍💻 Fix c...");
    }

    #[test]
    fn account_cli_version_and_session_info_render_all_selectors() {
        let globals = GlobalConfig::default();
        let working = MockScenario::Working.build_context();

        // account
        let account = AccountWidget;
        let mut acc_inst = WidgetInstance::new(widget_ids::ACCOUNT);
        assert_eq!(
            account
                .render(&working, &acc_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "dev@example.com (max)"
        );
        acc_inst
            .options
            .insert("display".to_owned(), json!("username"));
        assert_eq!(
            account
                .render(&working, &acc_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "dev"
        );
        acc_inst.options.insert("display".to_owned(), json!("plan"));
        assert_eq!(
            account
                .render(&working, &acc_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "max"
        );
        acc_inst
            .options
            .insert("display".to_owned(), json!("email"));
        assert_eq!(
            account
                .render(&working, &acc_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "dev@example.com"
        );
        assert!(
            account
                .render(
                    &RenderContext::default(),
                    &acc_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .is_hidden()
        );

        // cli_version
        let cli = CliVersionWidget;
        let mut cli_inst = WidgetInstance::new(widget_ids::CLI_VERSION);
        assert_eq!(
            cli.render(&working, &cli_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "v2.4.0"
        );
        cli_inst
            .options
            .insert("show_product".to_owned(), json!(true));
        assert_eq!(
            cli.render(&working, &cli_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "antigravity-cli v2.4.0"
        );
        cli_inst.raw = Some(true);
        assert_eq!(
            cli.render(&working, &cli_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "2.4.0"
        );

        // session_info
        let info = SessionInfoWidget;
        let mut info_inst = WidgetInstance::new(widget_ids::SESSION_INFO);
        info_inst.options.insert("id_chars".to_owned(), json!(9));
        assert_eq!(
            info.render(&working, &info_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "mock-sess"
        );
        info_inst
            .options
            .insert("field".to_owned(), json!("combined"));
        assert_eq!(
            info.render(&working, &info_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "mock-sess | Implement Wave 5 widget contract | max"
        );
    }

    #[test]
    fn session_widgets_label_precedence_and_retired_clock_option() {
        let globals = GlobalConfig::default();
        let working = MockScenario::Working.build_context();

        // session_clock retires options.label descriptor while honoring legacy options.label and WidgetInstance.label.
        assert!(
            !SessionClockWidget
                .descriptor()
                .options
                .iter()
                .any(|o| o.key == "label")
        );
        let mut clock_inst = WidgetInstance::new(widget_ids::SESSION_CLOCK);
        clock_inst.options.insert("label".to_owned(), json!("up"));
        assert_eq!(
            SessionClockWidget
                .render(
                    &working,
                    &clock_inst,
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "up 24m"
        );
        assert_eq!(
            SessionClockWidget
                .render(
                    &working,
                    &clock_inst.clone().with_label("clk"),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "clk 24m"
        );
        assert_eq!(
            SessionClockWidget
                .render(
                    &working,
                    &clock_inst.with_label(""),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "24m"
        );

        // cli_version default "", show_product when no explicit label, explicit label/"" override show_product.
        let mut cli_inst = WidgetInstance::new(widget_ids::CLI_VERSION);
        cli_inst
            .options
            .insert("show_product".to_owned(), json!(true));
        assert_eq!(
            CliVersionWidget
                .render(&working, &cli_inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            "antigravity-cli v2.4.0"
        );
        assert_eq!(
            CliVersionWidget
                .render(
                    &working,
                    &cli_inst.clone().with_label("agy"),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "agy v2.4.0"
        );
        assert_eq!(
            CliVersionWidget
                .render(
                    &working,
                    &cli_inst.with_label(""),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "v2.4.0"
        );

        // conversation_title, account, session_info support WidgetInstance.label.
        assert_eq!(
            ConversationTitleWidget
                .render(
                    &working,
                    &WidgetInstance::new(widget_ids::CONVERSATION_TITLE).with_label("chat"),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "chat Implement Wave 5 widget contract"
        );
        assert_eq!(
            AccountWidget
                .render(
                    &working,
                    &WidgetInstance::new(widget_ids::ACCOUNT).with_label("acct"),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "acct dev@example.com (max)"
        );
        assert_eq!(
            SessionInfoWidget
                .render(
                    &working,
                    &WidgetInstance::new(widget_ids::SESSION_INFO).with_label("sid"),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "sid mock-sess-wo"
        );
    }
}
