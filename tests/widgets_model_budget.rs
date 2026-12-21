use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use agy_statusline::config::{
    Config, GlobalConfig, HideCondition, LineConfig, NumberFormatConfig, NumberFormatMode,
    WidgetInstance, builtin_presets, widget_ids,
};
use agy_statusline::ingest::{
    ContextWindowPayload, CostPayload, ModelPayload, PayloadDecodeStatus, QuotaBucketPayload,
    RenderContext, RenderTarget, StdinPayload, decode_stdin_payload,
};
use agy_statusline::widgets::{
    MOCK_NOW_EPOCH_MS, MockScenario, RenderEvalOptions, Severity, SpanRole, WidgetCategory,
    WidgetOutput, WidgetRegistry,
};
use serde_json::json;

const PHASE3_IDS: &[&str] = &[
    widget_ids::MODEL,
    widget_ids::CONTEXT_WINDOW,
    widget_ids::CONTEXT_BAR,
    widget_ids::TOKENS,
    widget_ids::QUOTA,
    widget_ids::COST,
];

fn assert_escape_free(output: &WidgetOutput, context_label: &str) {
    if let WidgetOutput::Visible(segment) = output {
        assert!(
            !segment.is_empty(),
            "visible segment must not be empty ({context_label})"
        );
        for span in &segment.spans {
            assert!(
                !span.text.chars().any(|ch| ch.is_ascii_control()),
                "span {:?} contains ASCII control character ({context_label})",
                span.text
            );
            assert!(
                !span.text.contains('\x1b'),
                "span {:?} contains ESC ({context_label})",
                span.text
            );
        }
        let plain = segment.plain_text();
        assert!(
            !plain.chars().any(|ch| ch.is_ascii_control()),
            "plain_text {plain:?} contains control chars ({context_label})"
        );
    }
}

fn load_fixture(name: &str) -> RenderContext {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/payloads")
        .join(name);
    let bytes = fs::read(&path).expect("read payload fixture");
    let decoded = decode_stdin_payload(&bytes);
    assert_eq!(decoded.status, PayloadDecodeStatus::Valid);
    RenderContext::from_decode_result(decoded, MOCK_NOW_EPOCH_MS)
}

#[test]
fn registry_wires_all_23_builtins_including_all_6_phase3_widgets() {
    let registry = WidgetRegistry::with_builtins();
    assert!(registry.len() >= 23);

    assert_eq!(registry.by_category(WidgetCategory::ModelContext).len(), 3);
    assert_eq!(registry.by_category(WidgetCategory::UsageBudget).len(), 3);

    for &id in PHASE3_IDS {
        let desc = registry
            .descriptor(id)
            .unwrap_or_else(|| panic!("missing Phase 3 widget {id}"));
        assert_eq!(desc.id, id);
        assert!(!desc.display_name.is_empty());
        assert!(!desc.description.is_empty());
        assert!(!desc.keywords.is_empty());
        assert!(
            desc.options.iter().any(|opt| opt.key == "icon"),
            "widget {id} should expose 'icon' option"
        );
    }

    assert!(
        registry
            .search("quota")
            .iter()
            .any(|d| d.id == widget_ids::QUOTA)
    );
    assert!(
        registry
            .search("braille")
            .iter()
            .any(|d| d.id == widget_ids::CONTEXT_BAR)
            || registry
                .search("progress")
                .iter()
                .any(|d| d.id == widget_ids::CONTEXT_BAR)
    );

    let cfg = Config {
        lines: vec![LineConfig {
            widgets: PHASE3_IDS
                .iter()
                .copied()
                .map(WidgetInstance::new)
                .collect(),
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    assert!(
        registry
            .demand_for_config(&cfg, RenderTarget::StatusLine)
            .is_empty()
    );
}

#[test]
fn all_six_phase3_widgets_render_safely_across_mocks_fixtures_presets_and_empty_contexts() {
    let registry = WidgetRegistry::with_builtins();
    let globals = GlobalConfig::default();
    let eval = RenderEvalOptions::default();

    for &scenario in MockScenario::ALL {
        let ctx = scenario.build_context();
        for &id in PHASE3_IDS {
            let out =
                registry.render_widget(&ctx, &WidgetInstance::new(id), &globals, eval.clone());
            assert_escape_free(&out, &format!("mock:{scenario}:{id}"));
        }
    }

    let fixtures_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/payloads");
    let mut fixture_paths: Vec<PathBuf> = fs::read_dir(&fixtures_dir)
        .expect("read payload fixtures dir")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    fixture_paths.sort();
    assert_eq!(fixture_paths.len(), 12);

    for path in fixture_paths {
        let bytes = fs::read(&path).expect("read fixture");
        let decoded = decode_stdin_payload(&bytes);
        assert_eq!(decoded.status, PayloadDecodeStatus::Valid);
        let ctx = RenderContext::from_decode_result(decoded, MOCK_NOW_EPOCH_MS);

        for &id in PHASE3_IDS {
            let out =
                registry.render_widget(&ctx, &WidgetInstance::new(id), &globals, eval.clone());
            assert_escape_free(&out, &format!("fixture:{}:{id}", path.display()));
        }
    }

    let empty_ctx = RenderContext::default();
    for &id in PHASE3_IDS {
        let out =
            registry.render_widget(&empty_ctx, &WidgetInstance::new(id), &globals, eval.clone());
        assert!(out.is_hidden(), "expected {id} to hide on empty context");
    }

    let working = MockScenario::Working.build_context();
    for preset in builtin_presets() {
        for widget in preset
            .lines
            .iter()
            .flat_map(|line| line.widgets.iter())
            .chain(preset.title.iter().flat_map(|t| t.widgets.iter()))
        {
            if PHASE3_IDS.contains(&widget.widget_type.as_str()) {
                let mut preset_globals = GlobalConfig::default();
                preset.visual_globals.apply_to(&mut preset_globals);
                let out = registry.render_widget(&working, widget, &preset_globals, eval.clone());
                assert_escape_free(
                    &out,
                    &format!("preset:{}:{}", preset.id, widget.widget_type),
                );
                assert!(out.is_visible());
            }
        }
    }
}

#[test]
fn model_widget_covers_display_name_id_effort_raw_and_hide() {
    let registry = WidgetRegistry::with_builtins();
    let ctx = load_fixture("quota_buckets_and_cost.json");
    let globals = GlobalConfig::default();

    let mut inst = WidgetInstance::new(widget_ids::MODEL);
    inst.options.insert("icon".to_owned(), json!("🤖"));

    let out = registry.render_widget(&ctx, &inst, &globals, RenderEvalOptions::default());
    assert_eq!(out.plain_text(), "🤖 Claude Opus 4.1 (high)");
    let seg = out.as_segment().unwrap();
    assert_eq!(seg.spans[0].role, SpanRole::Icon);
    assert_eq!(
        seg.spans
            .iter()
            .filter(|s| s.role == SpanRole::Paren)
            .count(),
        2
    );

    inst.options.insert("name_source".to_owned(), json!("id"));
    inst.options.insert("short_effort".to_owned(), json!(true));
    let globals_min = GlobalConfig {
        minimalist: true,
        ..GlobalConfig::default()
    };
    let min_out = registry.render_widget(&ctx, &inst, &globals_min, RenderEvalOptions::default());
    assert_eq!(min_out.plain_text(), "claude-opus-4-1 (H)");

    inst.options.insert("show_effort".to_owned(), json!(false));
    inst.raw = Some(false);
    let no_effort_out =
        registry.render_widget(&ctx, &inst, &globals_min, RenderEvalOptions::default());
    assert_eq!(no_effort_out.plain_text(), "🤖 claude-opus-4-1");
}

#[test]
fn context_window_and_bar_cover_thresholds_styles_widths_and_number_formats() {
    let registry = WidgetRegistry::with_builtins();
    let globals = GlobalConfig::default();

    let nominal_ctx = RenderContext::new(
        StdinPayload {
            context_window: Some(ContextWindowPayload {
                total_input_tokens: Some(63_600),
                total_output_tokens: Some(10_000),
                context_window_size: Some(200_000),
                used_percentage: Some(36.8),
                remaining_percentage: Some(63.2),
                ..ContextWindowPayload::default()
            }),
            exceeds_200k_tokens: Some(false),
            ..StdinPayload::default()
        },
        PayloadDecodeStatus::Valid,
        MOCK_NOW_EPOCH_MS,
    );

    let mut win = WidgetInstance::new(widget_ids::CONTEXT_WINDOW);
    assert_eq!(
        registry
            .render_widget(&nominal_ctx, &win, &globals, RenderEvalOptions::default())
            .plain_text(),
        "ctx 36.8%"
    );
    assert_eq!(
        registry
            .render_widget(&nominal_ctx, &win, &globals, RenderEvalOptions::default())
            .as_segment()
            .unwrap()
            .severity,
        Severity::Normal
    );

    win.options.insert("display".to_owned(), json!("remaining"));
    assert_eq!(
        registry
            .render_widget(&nominal_ctx, &win, &globals, RenderEvalOptions::default())
            .plain_text(),
        "ctx 63.2% left"
    );

    win.options.insert("display".to_owned(), json!("tokens"));
    assert_eq!(
        registry
            .render_widget(&nominal_ctx, &win, &globals, RenderEvalOptions::default())
            .plain_text(),
        "ctx 73.6k/200k"
    );

    win.options.insert("display".to_owned(), json!("both"));
    win.number_format = Some(NumberFormatConfig {
        mode: NumberFormatMode::Whole,
        decimals: None,
    });
    assert_eq!(
        registry
            .render_widget(&nominal_ctx, &win, &globals, RenderEvalOptions::default())
            .plain_text(),
        "ctx 37% (73600/200000)"
    );

    // exceeds_200k_tokens escalates nominal percentage to Warning
    let mut escalated_ctx = nominal_ctx.clone();
    escalated_ctx.payload.exceeds_200k_tokens = Some(true);
    let escalated = registry.render_widget(
        &escalated_ctx,
        &WidgetInstance::new(widget_ids::CONTEXT_WINDOW),
        &globals,
        RenderEvalOptions::default(),
    );
    assert_eq!(escalated.as_segment().unwrap().severity, Severity::Warning);

    // HighContext (>85%) triggers Critical on both context_window and context_bar
    let high_ctx = MockScenario::HighContext.build_context();
    assert_eq!(
        registry
            .render_widget(
                &high_ctx,
                &WidgetInstance::new(widget_ids::CONTEXT_WINDOW),
                &globals,
                RenderEvalOptions::default(),
            )
            .as_segment()
            .unwrap()
            .severity,
        Severity::Critical
    );

    let mut bar = WidgetInstance::new(widget_ids::CONTEXT_BAR);
    bar.options.insert("width".to_owned(), json!(20));
    bar.options.insert("style".to_owned(), json!("blocks"));
    bar.number_format = Some(NumberFormatConfig {
        mode: NumberFormatMode::Precise,
        decimals: Some(2),
    });
    let bar_out = registry.render_widget(&high_ctx, &bar, &globals, RenderEvalOptions::default());
    assert_eq!(bar_out.as_segment().unwrap().severity, Severity::Critical);
    assert_eq!(bar_out.plain_text(), "██████████████████░░ 88.40%");

    // Out-of-bounds clamping (150% -> 100%)
    let clamped_ctx = RenderContext::new(
        StdinPayload {
            context_window: Some(ContextWindowPayload {
                used_percentage: Some(150.0),
                ..ContextWindowPayload::default()
            }),
            ..StdinPayload::default()
        },
        PayloadDecodeStatus::Valid,
        MOCK_NOW_EPOCH_MS,
    );
    let mut clamp_bar = WidgetInstance::new(widget_ids::CONTEXT_BAR);
    clamp_bar.options.insert("width".to_owned(), json!(4));
    clamp_bar.options.insert("style".to_owned(), json!("ascii"));
    clamp_bar
        .options
        .insert("show_percent".to_owned(), json!(false));
    assert_eq!(
        registry
            .render_widget(
                &clamped_ctx,
                &clamp_bar,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "[====]"
    );
}

#[test]
fn tokens_widget_covers_all_modes_scopes_e6_formats_and_zero_hiding() {
    let registry = WidgetRegistry::with_builtins();
    let ctx = load_fixture("quota_buckets_and_cost.json");
    let globals = GlobalConfig::default();

    for (mode, expected) in [
        ("split", "in:76.4k out:11.8k"),
        ("total", "tok 88.2k"),
        ("input", "in 76.4k"),
        ("output", "out 11.8k"),
        ("cached", "cached 22k"),
    ] {
        let mut inst = WidgetInstance::new(widget_ids::TOKENS);
        inst.options.insert("mode".to_owned(), json!(mode));
        assert_eq!(
            registry
                .render_widget(&ctx, &inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            expected,
            "mode={mode}"
        );
    }

    let mut turn_inst = WidgetInstance::new(widget_ids::TOKENS);
    turn_inst
        .options
        .insert("scope".to_owned(), json!("current_turn"));
    turn_inst
        .options
        .insert("show_cached".to_owned(), json!(true));
    turn_inst.number_format = Some(NumberFormatConfig {
        mode: NumberFormatMode::Precise,
        decimals: None,
    });
    assert_eq!(
        registry
            .render_widget(&ctx, &turn_inst, &globals, RenderEvalOptions::default())
            .plain_text(),
        "in:54400 out:5800 (cached:22000)"
    );

    turn_inst.raw = Some(true);
    assert_eq!(
        registry
            .render_widget(&ctx, &turn_inst, &globals, RenderEvalOptions::default())
            .plain_text(),
        "54400/5800/22000"
    );

    // Zero hiding
    let zero_ctx = RenderContext::new(
        StdinPayload {
            context_window: Some(ContextWindowPayload {
                total_input_tokens: Some(0),
                total_output_tokens: Some(0),
                ..ContextWindowPayload::default()
            }),
            ..StdinPayload::default()
        },
        PayloadDecodeStatus::Valid,
        MOCK_NOW_EPOCH_MS,
    );
    let zero_inst =
        WidgetInstance::new(widget_ids::TOKENS).with_hide_when(vec![HideCondition::Zero]);
    assert!(
        registry
            .render_widget(
                &zero_ctx,
                &zero_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .is_hidden()
    );
}

#[test]
fn quota_widget_covers_all_four_selection_modes_on_fixture_and_edge_cases() {
    let registry = WidgetRegistry::with_builtins();
    let ctx = load_fixture("quota_buckets_and_cost.json");
    let globals = GlobalConfig::default();

    // 1. active_model matches "claude-opus-4-1" -> "5h 32% (4h30m)", Normal (legacy windowless fixture preserved)
    let active_out = registry.render_widget(
        &ctx,
        &WidgetInstance::new(widget_ids::QUOTA),
        &globals,
        RenderEvalOptions::default(),
    );
    assert_eq!(active_out.plain_text(), "5h 32% (4h30m)");
    assert_eq!(active_out.as_segment().unwrap().severity, Severity::Normal);

    // 2. lowest_remaining skips disabled "gemini-2.5-flash" and chooses "claude-opus-4-1"
    let mut lowest_inst = WidgetInstance::new(widget_ids::QUOTA);
    lowest_inst
        .options
        .insert("selection".to_owned(), json!("lowest_remaining"));
    lowest_inst
        .options
        .insert("show_bucket_name".to_owned(), json!("always"));
    lowest_inst
        .options
        .insert("unit".to_owned(), json!("amount"));
    let lowest_out =
        registry.render_widget(&ctx, &lowest_inst, &globals, RenderEvalOptions::default());
    assert_eq!(lowest_out.plain_text(), "5h claude-opus-4-1: 320 (4h30m)");

    // 3. specific (case-insensitive fallback + missing returns Hidden); suffixless key -> "quota" label
    let mut spec_inst = WidgetInstance::new(widget_ids::QUOTA);
    spec_inst
        .options
        .insert("selection".to_owned(), json!("specific"));
    spec_inst
        .options
        .insert("bucket".to_owned(), json!("GEMINI-2.5-PRO"));
    spec_inst
        .options
        .insert("show_reset".to_owned(), json!(false));
    assert_eq!(
        registry
            .render_widget(&ctx, &spec_inst, &globals, RenderEvalOptions::default())
            .plain_text(),
        "quota 85%"
    );

    spec_inst
        .options
        .insert("bucket".to_owned(), json!("nonexistent-bucket"));
    assert!(
        registry
            .render_widget(&ctx, &spec_inst, &globals, RenderEvalOptions::default())
            .is_hidden()
    );

    // 4. all mode sorted deterministically & bounded by max_buckets; worst severity wins
    let mut all_inst = WidgetInstance::new(widget_ids::QUOTA);
    all_inst
        .options
        .insert("selection".to_owned(), json!("all"));
    all_inst.options.insert("max_buckets".to_owned(), json!(3));
    all_inst
        .options
        .insert("show_reset".to_owned(), json!(false));
    let all_out = registry.render_widget(&ctx, &all_inst, &globals, RenderEvalOptions::default());
    assert_eq!(
        all_out.plain_text(),
        "5h claude-opus-4-1: 32% | gemini-2.5-flash: 0% (disabled) | gemini-2.5-pro: 85%"
    );
    assert_eq!(all_out.as_segment().unwrap().severity, Severity::Critical);

    // Float clamping (NaN -> skipped/--, >1.0 -> 100%, <0.0 -> 0%)
    let mut odd_quota = BTreeMap::new();
    odd_quota.insert(
        "over".to_owned(),
        QuotaBucketPayload {
            remaining_fraction: Some(1.75),
            ..QuotaBucketPayload::default()
        },
    );
    odd_quota.insert(
        "nan_bucket".to_owned(),
        QuotaBucketPayload {
            remaining_fraction: Some(f64::NAN),
            remaining_amount: Some(42.0),
            ..QuotaBucketPayload::default()
        },
    );
    let odd_ctx = RenderContext::new(
        StdinPayload {
            model: Some(ModelPayload {
                id: Some("over".to_owned()),
                ..ModelPayload::default()
            }),
            quota: odd_quota,
            ..StdinPayload::default()
        },
        PayloadDecodeStatus::Valid,
        MOCK_NOW_EPOCH_MS,
    );
    assert_eq!(
        registry
            .render_widget(
                &odd_ctx,
                &WidgetInstance::new(widget_ids::QUOTA),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "5h 100%"
    );

    let mut nan_inst = WidgetInstance::new(widget_ids::QUOTA);
    nan_inst
        .options
        .insert("selection".to_owned(), json!("specific"));
    nan_inst
        .options
        .insert("bucket".to_owned(), json!("nan_bucket"));
    assert_eq!(
        registry
            .render_widget(&odd_ctx, &nan_inst, &globals, RenderEvalOptions::default())
            .plain_text(),
        "quota 42"
    );
}

#[test]
fn quota_widget_covers_live_antigravity_windows_families_and_human_labels() {
    let registry = WidgetRegistry::with_builtins();
    let globals = GlobalConfig::default();

    let mut live_quota = BTreeMap::new();
    live_quota.insert(
        "3p-5h".to_owned(),
        QuotaBucketPayload {
            remaining_fraction: Some(1.0),
            ..QuotaBucketPayload::default()
        },
    );
    live_quota.insert(
        "3p-weekly".to_owned(),
        QuotaBucketPayload {
            remaining_fraction: Some(1.0),
            ..QuotaBucketPayload::default()
        },
    );
    live_quota.insert(
        "gemini-5h".to_owned(),
        QuotaBucketPayload {
            remaining_fraction: Some(0.794),
            reset_in_seconds: Some(0),
            ..QuotaBucketPayload::default()
        },
    );
    live_quota.insert(
        "gemini-weekly".to_owned(),
        QuotaBucketPayload {
            remaining_fraction: Some(0.757),
            reset_in_seconds: Some(44_580),
            ..QuotaBucketPayload::default()
        },
    );

    let make_ctx = |model: Option<ModelPayload>, quota: BTreeMap<String, QuotaBucketPayload>| {
        RenderContext::new(
            StdinPayload {
                model,
                quota,
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            MOCK_NOW_EPOCH_MS,
        )
    };

    // 1. active_model Gemini family across window: 5h, weekly, any
    let gemini_ctx = make_ctx(
        Some(ModelPayload {
            id: Some("Gemini 4 Hydrogen (Low)".to_owned()),
            ..ModelPayload::default()
        }),
        live_quota.clone(),
    );
    assert_eq!(
        registry
            .render_widget(
                &gemini_ctx,
                &WidgetInstance::new(widget_ids::QUOTA),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "5h 79.4% (0s)"
    );

    let mut weekly_inst = WidgetInstance::new(widget_ids::QUOTA);
    weekly_inst
        .options
        .insert("window".to_owned(), json!("weekly"));
    assert_eq!(
        registry
            .render_widget(
                &gemini_ctx,
                &weekly_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "7d 75.7% (12h23m)"
    );

    let mut any_inst = WidgetInstance::new(widget_ids::QUOTA);
    any_inst.options.insert("window".to_owned(), json!("any"));
    assert_eq!(
        registry
            .render_widget(
                &gemini_ctx,
                &any_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "quota 75.7% (12h23m)"
    );

    // 2. active_model display_name fallback (model.id absent) and 3P family matching
    let display_gemini_ctx = make_ctx(
        Some(ModelPayload {
            display_name: Some("Gemini 2.5 Flash".to_owned()),
            ..ModelPayload::default()
        }),
        live_quota.clone(),
    );
    assert_eq!(
        registry
            .render_widget(
                &display_gemini_ctx,
                &WidgetInstance::new(widget_ids::QUOTA),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "5h 79.4% (0s)"
    );

    let claude_ctx = make_ctx(
        Some(ModelPayload {
            id: Some("claude-opus-4-1".to_owned()),
            ..ModelPayload::default()
        }),
        live_quota.clone(),
    );
    assert_eq!(
        registry
            .render_widget(
                &claude_ctx,
                &WidgetInstance::new(widget_ids::QUOTA),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "5h 100%"
    );
    assert_eq!(
        registry
            .render_widget(
                &claude_ctx,
                &weekly_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "7d 100%"
    );

    // 3. Absent model metadata falls back deterministically without leaking raw keys
    let no_model_ctx = make_ctx(None, live_quota.clone());
    assert_eq!(
        registry
            .render_widget(
                &no_model_ctx,
                &WidgetInstance::new(widget_ids::QUOTA),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "5h 79.4% (0s)"
    );

    // 4. Missing requested window on windowed payload hides as no_data; specific bypasses filter
    let mut weekly_only = BTreeMap::new();
    weekly_only.insert(
        "gemini-weekly".to_owned(),
        QuotaBucketPayload {
            remaining_fraction: Some(0.757),
            reset_in_seconds: Some(44_580),
            ..QuotaBucketPayload::default()
        },
    );
    let weekly_only_ctx = make_ctx(
        Some(ModelPayload {
            id: Some("Gemini 4".to_owned()),
            ..ModelPayload::default()
        }),
        weekly_only,
    );
    assert!(
        registry
            .render_widget(
                &weekly_only_ctx,
                &WidgetInstance::new(widget_ids::QUOTA),
                &globals,
                RenderEvalOptions::default()
            )
            .is_hidden()
    );
    let mut specific_weekly = WidgetInstance::new(widget_ids::QUOTA);
    specific_weekly
        .options
        .insert("selection".to_owned(), json!("specific"));
    specific_weekly
        .options
        .insert("bucket".to_owned(), json!("gemini-weekly"));
    assert_eq!(
        registry
            .render_widget(
                &weekly_only_ctx,
                &specific_weekly,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "7d 75.7% (12h23m)"
    );

    // 5. Single-mention "all" formatting and show_bucket_name modes
    let mut all_5h = WidgetInstance::new(widget_ids::QUOTA);
    all_5h.options.insert("selection".to_owned(), json!("all"));
    assert_eq!(
        registry
            .render_widget(&gemini_ctx, &all_5h, &globals, RenderEvalOptions::default())
            .plain_text(),
        "5h 3P 100% | Gemini 79.4% (0s)"
    );

    let mut all_weekly = all_5h.clone();
    all_weekly
        .options
        .insert("window".to_owned(), json!("weekly"));
    assert_eq!(
        registry
            .render_widget(
                &gemini_ctx,
                &all_weekly,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "7d 3P 100% | Gemini 75.7% (12h23m)"
    );

    let mut all_any = all_5h.clone();
    all_any.options.insert("window".to_owned(), json!("any"));
    assert_eq!(
        registry
            .render_widget(
                &gemini_ctx,
                &all_any,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "3P 5h 100% | 3P 7d 100% | Gemini 5h 79.4% (0s)"
    );

    // show_bucket_name: human, raw, legacy always, never
    for (mode, expected_single, expected_all) in [
        ("auto", "5h 79.4% (0s)", "5h 3P 100% | Gemini 79.4% (0s)"),
        (
            "human",
            "5h Gemini 5h 79.4% (0s)",
            "5h 3P 5h 100% | Gemini 5h 79.4% (0s)",
        ),
        (
            "raw",
            "5h gemini-5h: 79.4% (0s)",
            "5h 3p-5h: 100% | gemini-5h: 79.4% (0s)",
        ),
        (
            "always",
            "5h gemini-5h: 79.4% (0s)",
            "5h 3p-5h: 100% | gemini-5h: 79.4% (0s)",
        ),
        ("never", "5h 79.4% (0s)", "5h 100% | 79.4% (0s)"),
    ] {
        let mut single = WidgetInstance::new(widget_ids::QUOTA);
        single
            .options
            .insert("show_bucket_name".to_owned(), json!(mode));
        assert_eq!(
            registry
                .render_widget(&gemini_ctx, &single, &globals, RenderEvalOptions::default())
                .plain_text(),
            expected_single,
            "single mode={mode}"
        );

        let mut all = all_5h.clone();
        all.options
            .insert("show_bucket_name".to_owned(), json!(mode));
        assert_eq!(
            registry
                .render_widget(&gemini_ctx, &all, &globals, RenderEvalOptions::default())
                .plain_text(),
            expected_all,
            "all mode={mode}"
        );
    }

    // 6. Explicit label: "", custom label override, and raw/minimalist suppression
    assert_eq!(
        registry
            .render_widget(
                &gemini_ctx,
                &all_5h.clone().with_label(""),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "3P 100% | Gemini 79.4% (0s)"
    );
    assert_eq!(
        registry
            .render_widget(
                &gemini_ctx,
                &WidgetInstance::new(widget_ids::QUOTA).with_label("lim"),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "lim 79.4% (0s)"
    );

    let mut raw_inst = WidgetInstance::new(widget_ids::QUOTA);
    raw_inst.raw = Some(true);
    assert_eq!(
        registry
            .render_widget(
                &gemini_ctx,
                &raw_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "79.4% (0s)"
    );

    let min_globals = GlobalConfig {
        minimalist: true,
        ..GlobalConfig::default()
    };
    assert_eq!(
        registry
            .render_widget(
                &gemini_ctx,
                &all_5h,
                &min_globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "3P 100% | Gemini 79.4% (0s)"
    );
}

#[test]
fn cost_widget_covers_estimated_subagent_e6_modes_and_zero_hiding() {
    let registry = WidgetRegistry::with_builtins();
    let ctx = load_fixture("quota_buckets_and_cost.json");
    let globals = GlobalConfig::default();

    assert_eq!(
        registry
            .render_widget(
                &ctx,
                &WidgetInstance::new(widget_ids::COST),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "~$4.86"
    );

    let mut sub_inst = WidgetInstance::new(widget_ids::COST);
    sub_inst
        .options
        .insert("show_subagent".to_owned(), json!(true));
    sub_inst.number_format = Some(NumberFormatConfig {
        mode: NumberFormatMode::Precise,
        decimals: Some(3),
    });
    assert_eq!(
        registry
            .render_widget(&ctx, &sub_inst, &globals, RenderEvalOptions::default())
            .plain_text(),
        "~$4.860 (sub: $1.240)"
    );

    sub_inst
        .options
        .insert("show_estimated_tilde".to_owned(), json!(false));
    sub_inst.number_format = Some(NumberFormatConfig {
        mode: NumberFormatMode::Whole,
        decimals: None,
    });
    assert_eq!(
        registry
            .render_widget(&ctx, &sub_inst, &globals, RenderEvalOptions::default())
            .plain_text(),
        "$5 (sub: $1)"
    );

    let zero_ctx = RenderContext::new(
        StdinPayload {
            cost: Some(CostPayload {
                total_usd: Some(0.0),
                subagent_usd: Some(0.0),
                estimated: Some(false),
                ..CostPayload::default()
            }),
            ..StdinPayload::default()
        },
        PayloadDecodeStatus::Valid,
        MOCK_NOW_EPOCH_MS,
    );
    let hide_zero = WidgetInstance::new(widget_ids::COST).with_hide_when(vec![HideCondition::Zero]);
    assert!(
        registry
            .render_widget(
                &zero_ctx,
                &hide_zero,
                &globals,
                RenderEvalOptions::default()
            )
            .is_hidden()
    );
}

#[test]
fn phase3_model_and_budget_widgets_support_configurable_labels() {
    let registry = WidgetRegistry::with_builtins();
    let ctx = load_fixture("quota_buckets_and_cost.json");
    let globals = GlobalConfig::default();

    for &id in PHASE3_IDS {
        assert!(
            registry.descriptor(id).unwrap().capabilities.supports_label,
            "{id} must support configurable labels"
        );
    }

    // context_window retired options.label descriptor while honoring legacy options.label and WidgetInstance.label.
    let cw_desc = registry.descriptor(widget_ids::CONTEXT_WINDOW).unwrap();
    assert!(!cw_desc.options.iter().any(|o| o.key == "label"));

    let mut legacy_cw = WidgetInstance::new(widget_ids::CONTEXT_WINDOW);
    legacy_cw.options.insert("label".to_owned(), json!("C"));
    assert_eq!(
        registry
            .render_widget(&ctx, &legacy_cw, &globals, RenderEvalOptions::default())
            .plain_text(),
        "C 44.1%"
    );

    let mut rem_hidden = legacy_cw.with_label("");
    rem_hidden
        .options
        .insert("display".to_owned(), json!("remaining"));
    assert_eq!(
        registry
            .render_widget(&ctx, &rem_hidden, &globals, RenderEvalOptions::default())
            .plain_text(),
        "55.9% left"
    );

    // tokens honors custom label across all 5 modes (including outer prefix in split mode).
    for (mode, expected) in [
        ("split", "T in:76.4k out:11.8k"),
        ("total", "T 88.2k"),
        ("input", "T 76.4k"),
        ("output", "T 11.8k"),
        ("cached", "T 22k"),
    ] {
        let mut inst = WidgetInstance::new(widget_ids::TOKENS).with_label("T");
        inst.options.insert("mode".to_owned(), json!(mode));
        assert_eq!(
            registry
                .render_widget(&ctx, &inst, &globals, RenderEvalOptions::default())
                .plain_text(),
            expected,
            "mode={mode}"
        );
    }

    // quota supports explicit label on single-bucket fallback and preserves multi-bucket "all" mode.
    let mut fallback_quota = BTreeMap::new();
    fallback_quota.insert(
        "gemini-2.5-pro".to_owned(),
        QuotaBucketPayload {
            remaining_fraction: Some(0.42),
            ..QuotaBucketPayload::default()
        },
    );
    let fallback_ctx = RenderContext::new(
        StdinPayload {
            model: Some(ModelPayload {
                id: Some("claude-opus-4-1".to_owned()),
                ..ModelPayload::default()
            }),
            quota: fallback_quota,
            ..StdinPayload::default()
        },
        PayloadDecodeStatus::Valid,
        MOCK_NOW_EPOCH_MS,
    );
    assert_eq!(
        registry
            .render_widget(
                &fallback_ctx,
                &WidgetInstance::new(widget_ids::QUOTA).with_label("5h"),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "5h 42%"
    );

    let mut all_labeled = WidgetInstance::new(widget_ids::QUOTA).with_label("Q");
    all_labeled
        .options
        .insert("selection".to_owned(), json!("all"));
    all_labeled
        .options
        .insert("show_reset".to_owned(), json!(false));
    assert_eq!(
        registry
            .render_widget(&ctx, &all_labeled, &globals, RenderEvalOptions::default())
            .plain_text(),
        "Q claude-opus-4-1: 32% | gemini-2.5-flash: 0% (disabled) | gemini-2.5-pro: 85%"
    );

    // model, context_bar, cost accept WidgetInstance.label.
    assert_eq!(
        registry
            .render_widget(
                &ctx,
                &WidgetInstance::new(widget_ids::MODEL).with_label("M"),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "M Claude Opus 4.1 (high)"
    );
    assert_eq!(
        registry
            .render_widget(
                &ctx,
                &WidgetInstance::new(widget_ids::CONTEXT_BAR).with_label("B"),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "B [====      ] 44.1%"
    );
    assert_eq!(
        registry
            .render_widget(
                &ctx,
                &WidgetInstance::new(widget_ids::COST).with_label("$"),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "$ ~$4.86"
    );
}

#[test]
fn quota_side_by_side_5h_and_weekly_isolation_and_model_effort_dedup() {
    let registry = WidgetRegistry::with_builtins();
    let globals = GlobalConfig::default();

    let inst_5h = WidgetInstance::new(widget_ids::QUOTA);
    let mut inst_weekly = WidgetInstance::new(widget_ids::QUOTA);
    inst_weekly
        .options
        .insert("window".to_owned(), json!("weekly"));

    // 1. Non-hyphenated delimited buckets + Neon/Carbon/Helium/Hydrogen vs 3P family isolation
    let mut non_hyphen_quota = BTreeMap::new();
    non_hyphen_quota.insert(
        "gemini_5hr".to_owned(),
        QuotaBucketPayload {
            remaining_fraction: Some(0.84),
            reset_in_seconds: Some(7_200),
            ..QuotaBucketPayload::default()
        },
    );
    non_hyphen_quota.insert(
        "gemini:7d".to_owned(),
        QuotaBucketPayload {
            remaining_fraction: Some(0.61),
            reset_in_seconds: Some(172_800),
            ..QuotaBucketPayload::default()
        },
    );
    non_hyphen_quota.insert(
        "3p/5hour".to_owned(),
        QuotaBucketPayload {
            remaining_fraction: Some(0.95),
            reset_in_seconds: None,
            ..QuotaBucketPayload::default()
        },
    );
    non_hyphen_quota.insert(
        "3p week".to_owned(),
        QuotaBucketPayload {
            remaining_fraction: Some(0.50),
            reset_in_seconds: Some(259_200),
            ..QuotaBucketPayload::default()
        },
    );

    let hydrogen_ctx = RenderContext::new(
        StdinPayload {
            model: Some(ModelPayload {
                id: Some("gemini-4-hydrogen".to_owned()),
                display_name: Some("Gemini 4 Hydrogen (Low)".to_owned()),
                effort: Some("low".to_owned()),
                ..ModelPayload::default()
            }),
            quota: non_hyphen_quota.clone(),
            ..StdinPayload::default()
        },
        PayloadDecodeStatus::Valid,
        MOCK_NOW_EPOCH_MS,
    );
    assert_eq!(
        registry
            .render_widget(
                &hydrogen_ctx,
                &inst_5h,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "5h 84% (2h)"
    );
    assert_eq!(
        registry
            .render_widget(
                &hydrogen_ctx,
                &inst_weekly,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "7d 61% (2d)"
    );

    // Model widget suppresses redundant "(low)" / "(L)" when embedded in display_name
    let model_inst = WidgetInstance::new(widget_ids::MODEL);
    assert_eq!(
        registry
            .render_widget(
                &hydrogen_ctx,
                &model_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "Gemini 4 Hydrogen (Low)"
    );
    let mut short_model_inst = WidgetInstance::new(widget_ids::MODEL);
    short_model_inst
        .options
        .insert("short_effort".to_owned(), json!(true));
    assert_eq!(
        registry
            .render_widget(
                &hydrogen_ctx,
                &short_model_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "Gemini 4 Hydrogen (Low)"
    );

    // Non-effort parenthesized suffixes still append effort
    let preview_ctx = RenderContext::new(
        StdinPayload {
            model: Some(ModelPayload {
                id: Some("gemini-pro-preview".to_owned()),
                display_name: Some("Gemini Pro (Preview)".to_owned()),
                effort: Some("high".to_owned()),
                ..ModelPayload::default()
            }),
            ..StdinPayload::default()
        },
        PayloadDecodeStatus::Valid,
        MOCK_NOW_EPOCH_MS,
    );
    assert_eq!(
        registry
            .render_widget(
                &preview_ctx,
                &model_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "Gemini Pro (Preview) (high)"
    );

    // Bare "Carbon" / "Helium" / "Neon" models map to gemini buckets; Claude maps to 3p buckets
    for (id, exp_5h, exp_weekly) in [
        ("carbon-medium", "5h 84% (2h)", "7d 61% (2d)"),
        ("helium-pro", "5h 84% (2h)", "7d 61% (2d)"),
        ("Gemini Neon", "5h 84% (2h)", "7d 61% (2d)"),
        ("claude-opus-4-1", "5h 95%", "7d 50% (3d)"),
    ] {
        let ctx = RenderContext::new(
            StdinPayload {
                model: Some(ModelPayload {
                    id: Some(id.to_owned()),
                    ..ModelPayload::default()
                }),
                quota: non_hyphen_quota.clone(),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            MOCK_NOW_EPOCH_MS,
        );
        assert_eq!(
            registry
                .render_widget(&ctx, &inst_5h, &globals, RenderEvalOptions::default())
                .plain_text(),
            exp_5h,
            "id={id}"
        );
        assert_eq!(
            registry
                .render_widget(&ctx, &inst_weekly, &globals, RenderEvalOptions::default())
                .plain_text(),
            exp_weekly,
            "id={id}"
        );
    }

    // 2. Weekly-only windowless (> 18_000s) payload hides in 5h widget and renders in weekly widget
    let mut weekly_only_windowless = BTreeMap::new();
    weekly_only_windowless.insert(
        "gemini".to_owned(),
        QuotaBucketPayload {
            remaining_fraction: Some(0.42),
            reset_in_seconds: Some(432_000),
            ..QuotaBucketPayload::default()
        },
    );
    let weekly_only_ctx = RenderContext::new(
        StdinPayload {
            model: Some(ModelPayload {
                id: Some("Gemini Carbon".to_owned()),
                ..ModelPayload::default()
            }),
            quota: weekly_only_windowless,
            ..StdinPayload::default()
        },
        PayloadDecodeStatus::Valid,
        MOCK_NOW_EPOCH_MS,
    );
    assert!(
        registry
            .render_widget(
                &weekly_only_ctx,
                &inst_5h,
                &globals,
                RenderEvalOptions::default()
            )
            .is_hidden()
    );
    assert_eq!(
        registry
            .render_widget(
                &weekly_only_ctx,
                &inst_weekly,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "7d 42% (5d)"
    );
}
