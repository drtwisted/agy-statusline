use std::collections::BTreeSet;

use agy_statusline::config::{
    BasicColor, ColorSpec, Config, GlobalConfig, HideCondition, LineConfig, NumberFormatConfig,
    NumberFormatMode, TitleConfig, WidgetInstance, widget_ids,
};
use agy_statusline::ingest::{DataDemand, RenderContext, RenderTarget, TranscriptStart};
use agy_statusline::render::display_width_plain;
use agy_statusline::widgets::{
    EnumVariant, HideSignals, ICON_OPTION, MOCK_NOW_EPOCH_MS, MockScenario, OptionBag,
    OptionDefault, OptionDescriptor, OptionKind, OutputSpan, RegistryError, RenderEvalOptions,
    RenderedSegment, Severity, SpanRole, Widget, WidgetCapabilities, WidgetCategory,
    WidgetDescriptor, WidgetOutput, WidgetRegistry, effective_number_format, effective_raw,
    format_bytes_iec, format_currency_usd, format_duration_secs, format_f64, format_percent,
    format_u64, push_label_prefix, resolve_widget_label, sanitize_hyperlink_url, should_hide,
};
use serde_json::json;

struct PrBadgeWidget;

static PR_MODES: &[EnumVariant] = &[
    EnumVariant {
        value: "short",
        label: "Short",
        description: "Show PR number and check state.",
    },
    EnumVariant {
        value: "full",
        label: "Full",
        description: "Show PR number, branch, and check state.",
    },
];

static PR_FIELDS: &[EnumVariant] = &[
    EnumVariant {
        value: "number",
        label: "Number",
        description: "Include PR number.",
    },
    EnumVariant {
        value: "checks",
        label: "Checks",
        description: "Include CI check status.",
    },
];

static PR_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "enabled",
        label: "Enabled",
        description: "Enable PR badge rendering.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
    OptionDescriptor {
        key: "mode",
        label: "Display Mode",
        description: "Formatting mode for the PR badge.",
        kind: OptionKind::Enum { variants: PR_MODES },
        default: OptionDefault::Text("short"),
    },
    OptionDescriptor {
        key: "fields",
        label: "Fields",
        description: "Fields included in the badge.",
        kind: OptionKind::MultiSelect {
            variants: PR_FIELDS,
        },
        default: OptionDefault::TextList(&["number", "checks"]),
    },
    OptionDescriptor {
        key: "max_width",
        label: "Max Width",
        description: "Maximum badge width in cells.",
        kind: OptionKind::Int {
            min: 4,
            max: 64,
            step: 2,
        },
        default: OptionDefault::Int(24),
    },
    OptionDescriptor {
        key: "prefix",
        label: "Prefix",
        description: "Optional text prefix.",
        kind: OptionKind::Text {
            placeholder: "PR ",
            max_len: Some(12),
        },
        default: OptionDefault::Text("PR"),
    },
    OptionDescriptor {
        key: "accent_color",
        label: "Accent Color",
        description: "Badge accent color.",
        kind: OptionKind::Color,
        default: OptionDefault::Color(ColorSpec::Basic(BasicColor::BrightCyan)),
    },
];

static PR_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::NoVcs,
    HideCondition::NoData,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static PR_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: "custom_pr_badge",
    display_name: "Custom PR Badge",
    description: "v2 extension widget showing pull request status from collector extensions.",
    category: WidgetCategory::GitVcs,
    keywords: &["github", "pull-request", "ci", "v2"],
    options: PR_OPTIONS,
    supported_hide_conditions: PR_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: false,
        supports_dim_parens: true,
        supports_number_format: true,
        supports_hyperlink: true,
        is_layout_element: false,
    },
};

impl Widget for PrBadgeWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &PR_DESCRIPTOR
    }

    fn demand(&self, instance: &WidgetInstance) -> DataDemand {
        let bag = OptionBag::from_instance(instance);
        let mut custom_collectors = BTreeSet::from(["pr_status".to_owned()]);
        if bag.get_bool("fetch_checks", false) {
            custom_collectors.insert("pr_checks".to_owned());
        }
        DataDemand {
            git_core: true,
            git_remote: bag.get_bool("hyperlink", false),
            custom_collectors,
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
        if !bag.get_bool("enabled", true) {
            return WidgetOutput::Hidden;
        }

        let ext = ctx.extension("pr_status");
        let pr_num = ext.and_then(|v| v.get("number")).and_then(|v| v.as_u64());
        let mut signals = HideSignals::from_context(ctx);
        signals.no_data = pr_num.is_none();
        signals.is_zero = pr_num == Some(0);
        if should_hide(&instance.hide_when, signals, eval) {
            return WidgetOutput::Hidden;
        }

        let Some(num) = pr_num else {
            return WidgetOutput::Hidden;
        };

        let nf = effective_number_format(instance, globals);
        let formatted_num = format_u64(num, nf);
        let raw_mode = effective_raw(instance, globals);
        let mode = bag.get_enum("mode", &["short", "full"], "short");
        let accent = bag
            .get_color("accent_color")
            .unwrap_or(ColorSpec::Basic(BasicColor::BrightCyan));

        let mut spans = Vec::new();
        if !raw_mode && let Some(icon) = bag.get_non_empty_str("icon") {
            spans.push(OutputSpan::icon(icon));
            spans.push(OutputSpan::normal(" "));
        }
        if !raw_mode {
            let prefix = bag.get_str("prefix", "PR");
            spans.push(OutputSpan::label(format!("{prefix} ")));
        }

        let mut value_span = OutputSpan::value(format!("#{formatted_num}")).with_fg(accent);
        if let Some(url) = ext.and_then(|v| v.get("url")).and_then(|v| v.as_str()) {
            value_span = value_span.with_http_hyperlink(url);
        }
        spans.push(value_span);

        if mode == "full" {
            spans.push(OutputSpan::paren(" (open)"));
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(Severity::Success))
    }
}

#[test]
fn custom_v2_widget_lifecycle_registry_demand_and_render() {
    let mut registry = WidgetRegistry::new();
    assert!(registry.is_empty());

    registry.register(PrBadgeWidget).unwrap();
    assert_eq!(registry.len(), 1);
    assert_eq!(
        registry.register(PrBadgeWidget),
        Err(RegistryError::DuplicateWidgetId(
            "custom_pr_badge".to_owned()
        ))
    );

    let desc = registry.descriptor("custom_pr_badge").unwrap();
    assert_eq!(desc.category, WidgetCategory::GitVcs);
    assert_eq!(desc.options.len(), 7);
    assert!(desc.capabilities.supports_hyperlink);
    assert_eq!(desc.options[1].default.to_json(), json!(true));
    assert_eq!(
        desc.options[3].default.to_json(),
        json!(["number", "checks"])
    );
    assert_eq!(desc.options[6].default.to_json(), json!("bright_cyan"));

    assert_eq!(registry.by_category(WidgetCategory::GitVcs).len(), 1);
    assert!(registry.by_category(WidgetCategory::UsageBudget).is_empty());
    assert_eq!(registry.search("PULL-REQUEST").len(), 1);
    assert_eq!(registry.search("extension").len(), 1);
    assert!(registry.search("does-not-exist").is_empty());

    let mut custom_widget = WidgetInstance::new("custom_pr_badge")
        .with_hide_when(vec![HideCondition::Idle, HideCondition::MergeTargetHidden]);
    custom_widget.options.insert("icon".to_owned(), json!("🔀"));
    custom_widget
        .options
        .insert("mode".to_owned(), json!("invalid_mode"));
    custom_widget
        .options
        .insert("max_width".to_owned(), json!(999));
    custom_widget
        .options
        .insert("accent_color".to_owned(), json!("not_a_color"));
    custom_widget
        .options
        .insert("fetch_checks".to_owned(), json!(true));

    let mut git_branch = WidgetInstance::new(widget_ids::GIT_BRANCH);
    git_branch
        .options
        .insert("hyperlink".to_owned(), json!(true));

    let config = Config {
        lines: vec![LineConfig {
            widgets: vec![
                custom_widget.clone(),
                git_branch,
                WidgetInstance::new(widget_ids::GIT_CHANGES),
            ],
            ..LineConfig::default()
        }],
        title: TitleConfig {
            widgets: vec![WidgetInstance::new(widget_ids::CONVERSATION_TITLE)],
            ..TitleConfig::default()
        },
        ..Config::default()
    };

    let status_demand = registry.demand_for_config(&config, RenderTarget::StatusLine);
    assert!(status_demand.git_core);
    assert!(status_demand.git_diff_stats);
    assert!(status_demand.git_remote);
    assert_eq!(
        status_demand.custom_collectors,
        BTreeSet::from(["pr_checks".to_owned(), "pr_status".to_owned()])
    );

    let title_demand = registry.demand_for_config(&config, RenderTarget::Title);
    assert!(title_demand.is_empty());

    // Idle scenario hides due to HideCondition::Idle.
    let mut idle_ctx = MockScenario::Idle.build_context();
    idle_ctx.insert_extension(
        "pr_status",
        json!({ "number": 108, "url": "https://github.com/org/repo/pull/108\x1b[0m\x07\n" }),
    );
    let idle_out = registry.render_widget(
        &idle_ctx,
        &custom_widget,
        &GlobalConfig::default(),
        RenderEvalOptions::default(),
    );
    assert!(idle_out.is_hidden());

    // Working scenario renders visible spans with sanitized hyperlink and fallback defaults.
    let mut working_ctx = MockScenario::Working.build_context();
    working_ctx.insert_extension(
        "pr_status",
        json!({ "number": 108, "url": "https://github.com/org/repo/pull/108\x1b\x07\n" }),
    );
    let working_out = registry.render_widget(
        &working_ctx,
        &custom_widget,
        &GlobalConfig::default(),
        RenderEvalOptions::default(),
    );
    assert_eq!(working_out.plain_text(), "🔀 PR #108");
    let seg = working_out.as_segment().unwrap();
    assert_eq!(seg.severity, Severity::Success);
    assert_eq!(seg.spans[0].role, SpanRole::Icon);
    assert_eq!(
        seg.spans[3].hyperlink.as_deref(),
        Some("https://github.com/org/repo/pull/108")
    );
    assert!(!working_out.plain_text().contains('\x1b'));

    // merge_target_hidden hides the widget via RenderEvalOptions.
    let merge_hidden = registry.render_widget(
        &working_ctx,
        &custom_widget,
        &GlobalConfig::default(),
        RenderEvalOptions {
            merge_target_hidden: true,
            ..RenderEvalOptions::default()
        },
    );
    assert!(merge_hidden.is_hidden());
}

#[test]
fn option_bag_hide_evaluator_formatters_and_url_sanitizer_behave_safely() {
    let mut map = std::collections::BTreeMap::new();
    map.insert("flag".to_owned(), json!("not_a_bool"));
    map.insert("count".to_owned(), json!(1_000_000));
    map.insert("color".to_owned(), json!(999));
    map.insert("choice".to_owned(), json!(42));
    map.insert("unknown".to_owned(), json!(true));
    let bag = OptionBag::new(&map);

    assert!(!bag.get_bool("flag", false));
    assert_eq!(bag.get_int("count", 1, 100, 16), 16);
    assert_eq!(bag.get_color("color"), None);
    assert_eq!(bag.get_enum("choice", &["a", "b"], "a"), "a");
    assert!(bag.contains_key("unknown"));

    let all_conditions = [
        HideCondition::Zero,
        HideCondition::NoVcs,
        HideCondition::NoData,
        HideCondition::Empty,
        HideCondition::DefaultValue,
        HideCondition::Idle,
        HideCondition::MergeTargetHidden,
    ];
    assert!(!should_hide(
        &all_conditions,
        HideSignals::default(),
        RenderEvalOptions::default()
    ));

    let compact = NumberFormatConfig::default();
    let precise = NumberFormatConfig {
        mode: NumberFormatMode::Precise,
        decimals: Some(2),
    };
    let whole = NumberFormatConfig {
        mode: NumberFormatMode::Whole,
        decimals: None,
    };

    assert_eq!(format_u64(12_400, compact), "12.4k");
    assert_eq!(format_u64(12_400, precise), "12400.00");
    assert_eq!(format_u64(12_400, whole), "12400");
    assert_eq!(format_f64(f64::NAN, compact), "--");
    assert_eq!(format_currency_usd(4.86, compact), "$4.86");
    assert_eq!(format_currency_usd(4.86, whole), "$5");
    assert_eq!(format_percent(88.4, compact), "88.4%");
    assert_eq!(format_percent(88.6, whole), "89%");
    assert_eq!(format_duration_secs(16_200), "4h30m");
    assert_eq!(format_bytes_iec(8 * 1_024 * 1_024 * 1_024, compact), "8GiB");

    assert_eq!(sanitize_hyperlink_url("ftp://example.com/file", true), None);
    assert_eq!(
        sanitize_hyperlink_url("https://example.com/\x1b]8;;bad\x07path\n", true),
        Some("https://example.com/]8;;badpath".to_owned())
    );
}

#[test]
fn mock_scenarios_are_complete_distinct_and_deterministic() {
    assert_eq!(MockScenario::ALL.len(), 5);

    let mut seen_states = BTreeSet::new();
    for &scenario in MockScenario::ALL {
        let ctx = scenario.build_context();
        assert_eq!(ctx, scenario.build_context());
        assert_eq!(ctx.now_epoch_ms, MOCK_NOW_EPOCH_MS);

        assert!(matches!(
            ctx.transcript_start,
            TranscriptStart::Available {
                created_at_epoch_ms,
                ..
            } if created_at_epoch_ms < MOCK_NOW_EPOCH_MS
        ));
        assert!(ctx.git.as_ref().and_then(|g| g.core.as_ref()).is_some());
        assert!(ctx.git.as_ref().and_then(|g| g.worktree.as_ref()).is_some());
        assert!(ctx.git.as_ref().and_then(|g| g.remote.as_ref()).is_some());
        assert!(ctx.memory.is_some());
        assert!(ctx.payload.quota.len() >= 2);
        assert!(ctx.payload.cost.is_some());

        seen_states.insert(format!(
            "{:?}:{:?}:{:?}",
            ctx.payload.agent_state,
            ctx.payload.tool_confirmation_pending,
            ctx.payload.exceeds_200k_tokens
        ));
    }

    assert_eq!(seen_states.len(), 5);
}

#[test]
fn mock_scenarios_expose_four_antigravity_buckets_and_resolve_gemini_vs_3p() {
    let registry = WidgetRegistry::with_builtins();
    let globals = GlobalConfig::default();
    let eval = RenderEvalOptions::default();

    let mut q_5h = WidgetInstance::new(widget_ids::QUOTA);
    q_5h.options.insert("window".to_owned(), json!("5h"));

    let mut q_weekly = WidgetInstance::new(widget_ids::QUOTA);
    q_weekly
        .options
        .insert("window".to_owned(), json!("weekly"));

    let expected = [
        (
            MockScenario::Idle,
            "5h 92% (4h30m)",
            "7d 88% (5d)",
            Severity::Normal,
        ),
        (
            MockScenario::Working,
            "5h 84% (3h15m)",
            "7d 79% (4d)",
            Severity::Normal,
        ),
        (
            MockScenario::ToolConfirm,
            "5h 74% (2h45m)",
            "7d 69% (3d12h)",
            Severity::Normal,
        ),
        (
            MockScenario::HighContext,
            "5h 24% (1h20m)",
            "7d 42% (2d)",
            Severity::Warning,
        ),
        (
            MockScenario::Error,
            "5h 5% (18m)",
            "7d 12% (1d)",
            Severity::Critical,
        ),
    ];

    for (scenario, exp_5h, exp_weekly, exp_5h_sev) in expected {
        let ctx = scenario.build_context();
        let keys: BTreeSet<&str> = ctx.payload.quota.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            BTreeSet::from(["gemini-5h", "gemini-weekly", "3p-5h", "3p-weekly"]),
            "scenario {scenario} must expose 4 canonical Antigravity buckets"
        );

        let out_5h = registry.render_widget(&ctx, &q_5h, &globals, eval.clone());
        assert_eq!(out_5h.plain_text(), exp_5h, "scenario {scenario} 5h");
        assert_eq!(
            out_5h.as_segment().unwrap().severity,
            exp_5h_sev,
            "scenario {scenario} 5h severity"
        );

        let out_weekly = registry.render_widget(&ctx, &q_weekly, &globals, eval.clone());
        assert_eq!(
            out_weekly.plain_text(),
            exp_weekly,
            "scenario {scenario} weekly"
        );
    }

    // Verify third-party model routing against the 4-bucket mock quota map still selects 3p-*.
    let mut third_party_ctx = MockScenario::Working.build_context();
    if let Some(model) = third_party_ctx.payload.model.as_mut() {
        model.id = Some("claude-opus-4-1".to_owned());
        model.display_name = Some("Claude Opus 4.1".to_owned());
    }
    assert_eq!(
        registry
            .render_widget(&third_party_ctx, &q_5h, &globals, eval.clone())
            .plain_text(),
        "5h 68% (4h30m)"
    );
    assert_eq!(
        registry
            .render_widget(&third_party_ctx, &q_weekly, &globals, eval)
            .plain_text(),
        "7d 72% (5d)"
    );
}

struct DynamicDefaultLabelWidget;

static DYNAMIC_LABEL_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: "custom_dynamic_metric",
    display_name: "Custom Dynamic Metric",
    description: "v2 widget with option-driven default_label and supports_label = true.",
    category: WidgetCategory::WorkspaceHost,
    keywords: &["metric", "label", "v2"],
    options: &[],
    supported_hide_conditions: &[],
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        ..WidgetCapabilities::NONE
    },
};

impl Widget for DynamicDefaultLabelWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &DYNAMIC_LABEL_DESCRIPTOR
    }

    fn default_label(&self, instance: &WidgetInstance) -> &'static str {
        match OptionBag::from_instance(instance).get_enum("metric", &["cpu", "gpu"], "cpu") {
            "gpu" => "gpu",
            _ => "cpu",
        }
    }

    fn render(
        &self,
        _ctx: &RenderContext,
        instance: &WidgetInstance,
        globals: &GlobalConfig,
        _eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let mut spans = Vec::new();
        push_label_prefix(self, &mut spans, instance, globals);
        spans.push(OutputSpan::value("42%"));
        WidgetOutput::Visible(RenderedSegment::new(spans))
    }
}

#[test]
fn custom_v2_widget_dynamic_default_label_override_and_raw_suppression() {
    let mut registry = WidgetRegistry::new();
    registry.register(DynamicDefaultLabelWidget).unwrap();

    let widget = registry.get("custom_dynamic_metric").unwrap();
    assert!(widget.descriptor().capabilities.supports_label);

    let ctx = MockScenario::Working.build_context();
    let globals = GlobalConfig::default();

    let cpu_instance = WidgetInstance::new("custom_dynamic_metric");
    assert_eq!(widget.default_label(&cpu_instance), "cpu");
    assert_eq!(
        resolve_widget_label(widget, &cpu_instance, &globals).as_deref(),
        Some("cpu")
    );
    let cpu_out =
        registry.render_widget(&ctx, &cpu_instance, &globals, RenderEvalOptions::default());
    assert_eq!(cpu_out.plain_text(), "cpu 42%");
    let cpu_seg = cpu_out.as_segment().unwrap();
    assert_eq!(cpu_seg.spans[0], OutputSpan::label("cpu"));
    assert_eq!(cpu_seg.spans[1], OutputSpan::normal(" "));
    assert_eq!(cpu_seg.spans[2], OutputSpan::value("42%"));

    let mut gpu_instance = WidgetInstance::new("custom_dynamic_metric");
    gpu_instance
        .options
        .insert("metric".to_owned(), json!("gpu"));
    assert_eq!(widget.default_label(&gpu_instance), "gpu");
    assert_eq!(
        resolve_widget_label(widget, &gpu_instance, &globals).as_deref(),
        Some("gpu")
    );
    let gpu_out =
        registry.render_widget(&ctx, &gpu_instance, &globals, RenderEvalOptions::default());
    assert_eq!(gpu_out.plain_text(), "gpu 42%");

    // Top-level label overrides dynamic default_label.
    let overridden = gpu_instance.clone().with_label("VRAM");
    assert_eq!(
        resolve_widget_label(widget, &overridden, &globals).as_deref(),
        Some("VRAM")
    );
    assert_eq!(
        registry
            .render_widget(&ctx, &overridden, &globals, RenderEvalOptions::default())
            .plain_text(),
        "VRAM 42%"
    );

    // Explicit empty string hides label without enabling raw mode.
    let hidden_label = gpu_instance.clone().with_label("");
    assert_eq!(resolve_widget_label(widget, &hidden_label, &globals), None);
    assert_eq!(
        registry
            .render_widget(&ctx, &hidden_label, &globals, RenderEvalOptions::default())
            .plain_text(),
        "42%"
    );

    // Raw mode suppresses resolved label (both instance.raw and globals.minimalist).
    let mut raw_instance = overridden.clone();
    raw_instance.raw = Some(true);
    assert_eq!(resolve_widget_label(widget, &raw_instance, &globals), None);
    assert_eq!(
        registry
            .render_widget(&ctx, &raw_instance, &globals, RenderEvalOptions::default())
            .plain_text(),
        "42%"
    );

    let minimalist_globals = GlobalConfig {
        minimalist: true,
        ..GlobalConfig::default()
    };
    assert_eq!(
        resolve_widget_label(widget, &overridden, &minimalist_globals),
        None
    );
    assert_eq!(
        registry
            .render_widget(
                &ctx,
                &overridden,
                &minimalist_globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "42%"
    );
}

#[test]
fn all_33_builtin_widgets_default_nerd_icon_coverage_and_bmp_pua_width_one() {
    let registry = WidgetRegistry::with_builtins();
    assert_eq!(widget_ids::ALL.len(), 33);

    let iconless = [
        widget_ids::CONTEXT_BAR,
        widget_ids::CUSTOM_TEXT,
        widget_ids::CUSTOM_SYMBOL,
        widget_ids::SEPARATOR,
        widget_ids::FLEX_SPACER,
    ];

    let mut some_count = 0usize;
    let mut none_count = 0usize;

    for &id in widget_ids::ALL {
        let widget = registry
            .get(id)
            .unwrap_or_else(|| panic!("missing builtin widget {id}"));
        let inst = WidgetInstance::new(id);
        let icon = widget.default_nerd_icon(&inst);

        if iconless.contains(&id) {
            assert_eq!(icon, None, "expected None default_nerd_icon for {id}");
            none_count += 1;
        } else {
            let glyph = icon.unwrap_or_else(|| panic!("expected Some default_nerd_icon for {id}"));
            let chars: Vec<char> = glyph.chars().collect();
            assert_eq!(
                chars.len(),
                1,
                "default_nerd_icon for {id} must be single char, got {glyph:?}"
            );
            assert!(
                ('\u{E000}'..='\u{F8FF}').contains(&chars[0]),
                "default_nerd_icon for {id} ({:#x}) must be BMP PUA",
                chars[0] as u32
            );
            assert_eq!(
                display_width_plain(glyph),
                1,
                "default_nerd_icon for {id} must have display width 1"
            );
            some_count += 1;
        }
    }

    assert_eq!(some_count, 28);
    assert_eq!(none_count, 5);
}

#[test]
fn nerd_icon_precedence_suppression_agent_indicator_dedup_and_icon_option_presets() {
    let registry = WidgetRegistry::with_builtins();
    let ctx = MockScenario::Working.build_context();
    let globals = GlobalConfig::default();

    let cwd_widget = registry.get(widget_ids::CWD).unwrap();
    let agent_widget = registry.get(widget_ids::AGENT_STATE).unwrap();

    let eval_off = RenderEvalOptions::default().with_home_dir("/Users/shyguy");
    let eval_on = eval_off.clone().with_nerd_font(true);

    // 1. Omitted options.icon: nerd_font=false -> no icon, agent_state keeps ASCII indicator `>`.
    let cwd_inst = WidgetInstance::new(widget_ids::CWD);
    let agent_inst = WidgetInstance::new(widget_ids::AGENT_STATE);
    assert_eq!(
        cwd_widget
            .render(&ctx, &cwd_inst, &globals, eval_off.clone())
            .plain_text(),
        "~/playground/agy-statusline/src"
    );
    assert_eq!(
        agent_widget
            .render(&ctx, &agent_inst, &globals, eval_off)
            .plain_text(),
        "> WORKING"
    );

    // 2. Omitted options.icon + nerd_font=true -> default BMP icon + agent_state indicator dedup.
    let cwd_nerd = cwd_widget.render(&ctx, &cwd_inst, &globals, eval_on.clone());
    assert_eq!(
        cwd_nerd.plain_text(),
        "\u{f07b} ~/playground/agy-statusline/src"
    );
    assert_eq!(
        cwd_nerd.as_segment().unwrap().spans[0],
        OutputSpan::icon("\u{f07b}")
    );

    assert_eq!(
        agent_widget
            .render(&ctx, &agent_inst, &globals, eval_on.clone())
            .plain_text(),
        "\u{f135} WORKING"
    );

    // 3. Explicit options.show_indicator=true overrides dedup when default Nerd Font icon emits.
    let mut agent_explicit_ind = agent_inst.clone();
    agent_explicit_ind
        .options
        .insert("show_indicator".to_owned(), json!(true));
    assert_eq!(
        agent_widget
            .render(&ctx, &agent_explicit_ind, &globals, eval_on.clone())
            .plain_text(),
        "\u{f135} > WORKING"
    );

    // 4. Explicit options.icon="" or whitespace suppresses icon completely and restores indicator.
    for empty_val in ["", "   "] {
        let mut suppressed_cwd = cwd_inst.clone();
        suppressed_cwd
            .options
            .insert("icon".to_owned(), json!(empty_val));
        assert_eq!(
            cwd_widget
                .render(&ctx, &suppressed_cwd, &globals, eval_on.clone())
                .plain_text(),
            "~/playground/agy-statusline/src"
        );

        let mut suppressed_agent = agent_inst.clone();
        suppressed_agent
            .options
            .insert("icon".to_owned(), json!(empty_val));
        assert_eq!(
            agent_widget
                .render(&ctx, &suppressed_agent, &globals, eval_on.clone())
                .plain_text(),
            "> WORKING"
        );
    }

    // 4b. AgentStateWidget with show_indicator=false under nerd_font=true and icon="" emits neither icon nor indicator.
    let mut no_icon_no_ind_agent = agent_inst.clone();
    no_icon_no_ind_agent
        .options
        .insert("icon".to_owned(), json!(""));
    no_icon_no_ind_agent
        .options
        .insert("show_indicator".to_owned(), json!(false));
    assert_eq!(
        agent_widget
            .render(&ctx, &no_icon_no_ind_agent, &globals, eval_on.clone())
            .plain_text(),
        "WORKING"
    );

    // 4c. Non-string options.icon falls back to default_nerd_icon when eval.nerd_font=true.
    for non_str in [json!(123), json!(null)] {
        let mut non_str_cwd = cwd_inst.clone();
        non_str_cwd.options.insert("icon".to_owned(), non_str);
        assert_eq!(
            cwd_widget
                .render(&ctx, &non_str_cwd, &globals, eval_on.clone())
                .plain_text(),
            "\u{f07b} ~/playground/agy-statusline/src"
        );
    }

    // 5. Custom non-empty options.icon overrides default Nerd Font icon.
    let mut custom_agent = agent_inst.clone();
    custom_agent.options.insert("icon".to_owned(), json!("*"));
    assert_eq!(
        agent_widget
            .render(&ctx, &custom_agent, &globals, eval_on.clone())
            .plain_text(),
        "* WORKING"
    );

    // 6. raw=true suppresses both default Nerd Font (omitted options.icon) and custom icons.
    let mut raw_omitted_agent = agent_inst;
    raw_omitted_agent.raw = Some(true);
    assert_eq!(
        agent_widget
            .render(&ctx, &raw_omitted_agent, &globals, eval_on.clone())
            .plain_text(),
        "WORKING"
    );
    let mut raw_omitted_cwd = cwd_inst;
    raw_omitted_cwd.raw = Some(true);
    assert_eq!(
        cwd_widget
            .render(&ctx, &raw_omitted_cwd, &globals, eval_on.clone())
            .plain_text(),
        "~/playground/agy-statusline/src"
    );

    let mut raw_agent = custom_agent;
    raw_agent.raw = Some(true);
    assert_eq!(
        agent_widget
            .render(&ctx, &raw_agent, &globals, eval_on)
            .plain_text(),
        "WORKING"
    );

    // 7. ICON_OPTION preserves existing presets and adds all 12 BMP Nerd Font presets.
    let OptionKind::Glyph { presets } = ICON_OPTION.kind else {
        panic!("ICON_OPTION must use OptionKind::Glyph");
    };
    for legacy in ["", "●", "◆", "▸", "⚡", "📁", "🌿", "🤖", "⏱"] {
        assert!(
            presets.contains(&legacy),
            "missing legacy preset {legacy:?}"
        );
    }
    for nf in [
        "\u{f135}", "\u{f07b}", "\u{e0a0}", "\u{f2db}", "\u{f200}", "\u{f1c0}", "\u{f252}",
        "\u{f155}", "\u{f017}", "\u{f071}", "\u{f0e7}", "\u{f0c1}",
    ] {
        assert!(presets.contains(&nf), "missing Nerd Font preset {nf:?}");
        assert_eq!(display_width_plain(nf), 1);
    }
}
