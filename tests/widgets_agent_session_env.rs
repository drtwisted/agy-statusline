use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use agy_statusline::config::{
    Config, GlobalConfig, HideCondition, LineConfig, TitleConfig, WidgetInstance, builtin_presets,
    widget_ids,
};
use agy_statusline::ingest::{
    IngestOptions, PayloadDecodeStatus, RenderContext, RenderTarget, SubagentsTrackerSnapshot,
    TranscriptStart, decode_stdin_payload, ingest_from_bytes,
};
use agy_statusline::render::{InheritedColors, resolve_span_style};
use agy_statusline::widgets::{
    MOCK_NOW_EPOCH_MS, MockScenario, RenderEvalOptions, Severity, SpanRole, WidgetCategory,
    WidgetOutput, WidgetRegistry,
};
use serde_json::json;

const PHASE2_IDS: &[&str] = &[
    widget_ids::AGENT_STATE,
    widget_ids::TOOL_CONFIRMATION,
    widget_ids::ACTIVITY,
    widget_ids::SUBAGENTS,
    widget_ids::TASKS,
    widget_ids::MODES,
    widget_ids::CYCLE_MODE,
    widget_ids::SANDBOX,
    widget_ids::VIM_MODE,
    widget_ids::CONVERSATION_TITLE,
    widget_ids::ACCOUNT,
    widget_ids::CLI_VERSION,
    widget_ids::SESSION_INFO,
    widget_ids::SESSION_CLOCK,
    widget_ids::CWD,
    widget_ids::TERMINAL_WIDTH,
    widget_ids::MEMORY,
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

#[test]
fn registry_registers_all_seventeen_phase2_widgets_with_categories_keywords_and_icons() {
    let registry = WidgetRegistry::with_builtins();
    assert!(registry.len() >= PHASE2_IDS.len());

    assert_eq!(registry.by_category(WidgetCategory::AgentRuntime).len(), 5);
    assert_eq!(registry.by_category(WidgetCategory::ModesControl).len(), 4);
    assert_eq!(
        registry.by_category(WidgetCategory::SessionIdentity).len(),
        5
    );
    assert_eq!(registry.by_category(WidgetCategory::WorkspaceHost).len(), 3);

    for &id in PHASE2_IDS {
        let desc = registry
            .descriptor(id)
            .unwrap_or_else(|| panic!("missing built-in widget {id}"));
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
            .search("transcript")
            .iter()
            .any(|d| d.id == widget_ids::SESSION_CLOCK)
    );
    assert!(
        registry
            .search("sandbox")
            .iter()
            .any(|d| d.id == widget_ids::SANDBOX)
    );
    assert!(
        registry
            .search("memory")
            .iter()
            .any(|d| d.id == widget_ids::MEMORY)
    );
}

#[test]
fn all_seventeen_widgets_render_safely_across_mocks_fixtures_and_empty_contexts() {
    let registry = WidgetRegistry::with_builtins();
    let globals = GlobalConfig::default();
    let eval = RenderEvalOptions::default().with_home_dir("/Users/shyguy");

    // 1. All 5 canonical MockScenario contexts.
    for &scenario in MockScenario::ALL {
        let ctx = scenario.build_context();
        for &id in PHASE2_IDS {
            let out =
                registry.render_widget(&ctx, &WidgetInstance::new(id), &globals, eval.clone());
            assert_escape_free(&out, &format!("mock:{scenario}:{id}"));
        }
    }

    // 2. All 12 canonical JSON payload fixtures.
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
        let mut ctx = RenderContext::from_decode_result(decoded, MOCK_NOW_EPOCH_MS);
        ctx.transcript_start = TranscriptStart::Available {
            created_at_epoch_ms: MOCK_NOW_EPOCH_MS - 95_000,
            raw: "2026-12-12T10:28:25Z".to_owned(),
        };

        for &id in PHASE2_IDS {
            let out =
                registry.render_widget(&ctx, &WidgetInstance::new(id), &globals, eval.clone());
            assert_escape_free(&out, &format!("fixture:{}:{id}", path.display()));
        }
    }

    // 3. Empty/degraded RenderContext::default().
    let empty_ctx = RenderContext::default();
    for &id in PHASE2_IDS {
        let out =
            registry.render_widget(&empty_ctx, &WidgetInstance::new(id), &globals, eval.clone());
        assert_escape_free(&out, &format!("empty:{id}"));
    }
}

#[test]
fn data_demand_for_phase2_widgets_requests_b1_and_d5_only_when_configured() {
    let registry = WidgetRegistry::with_builtins();

    let clock_cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![WidgetInstance::new(widget_ids::SESSION_CLOCK)],
            ..LineConfig::default()
        }],
        title: TitleConfig {
            widgets: vec![WidgetInstance::new(widget_ids::MEMORY)],
            ..TitleConfig::default()
        },
        ..Config::default()
    };

    let status_demand = registry.demand_for_config(&clock_cfg, RenderTarget::StatusLine);
    assert!(status_demand.transcript_start);
    assert!(!status_demand.memory);

    let title_demand = registry.demand_for_config(&clock_cfg, RenderTarget::Title);
    assert!(title_demand.memory);
    assert!(!title_demand.transcript_start);

    // Remaining 14 Phase 2 widgets demand zero external collectors.
    let passive_widgets: Vec<WidgetInstance> = PHASE2_IDS
        .iter()
        .copied()
        .filter(|&id| {
            id != widget_ids::SESSION_CLOCK
                && id != widget_ids::MEMORY
                && id != widget_ids::SUBAGENTS
        })
        .map(WidgetInstance::new)
        .collect();
    let passive_cfg = Config {
        lines: vec![LineConfig {
            widgets: passive_widgets,
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    assert!(
        registry
            .demand_for_config(&passive_cfg, RenderTarget::StatusLine)
            .is_empty()
    );

    let subagents_cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![WidgetInstance::new(widget_ids::SUBAGENTS)],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    let subagents_demand = registry.demand_for_config(&subagents_cfg, RenderTarget::StatusLine);
    assert!(subagents_demand.subagents_tracker);
    assert!(!subagents_demand.is_empty());
}

#[test]
fn raw_minimalist_hide_rules_and_builtin_presets_work_for_phase2_widgets() {
    let registry = WidgetRegistry::with_builtins();
    let working = MockScenario::Working.build_context();
    let idle = MockScenario::Idle.build_context();
    let eval = RenderEvalOptions::default().with_home_dir("/Users/shyguy");

    let globals_min = GlobalConfig {
        minimalist: true,
        ..GlobalConfig::default()
    };

    // Icons & decorative labels are omitted under minimalist / raw.
    let mut clock = WidgetInstance::new(widget_ids::SESSION_CLOCK);
    clock.options.insert("icon".to_owned(), json!("⏱"));
    clock.options.insert("label".to_owned(), json!("up"));
    let rich_clock =
        registry.render_widget(&working, &clock, &GlobalConfig::default(), eval.clone());
    assert_eq!(rich_clock.plain_text(), "⏱ up 24m");
    assert_eq!(
        rich_clock.as_segment().unwrap().spans[0].role,
        SpanRole::Icon
    );

    let min_clock = registry.render_widget(&working, &clock, &globals_min, eval.clone());
    assert_eq!(min_clock.plain_text(), "24m");

    // merge_target_hidden hides any widget configured with HideCondition::MergeTargetHidden.
    let merge_eval = eval.clone().with_merge_target_hidden(true);
    for &id in PHASE2_IDS {
        let inst = WidgetInstance::new(id).with_hide_when(vec![HideCondition::MergeTargetHidden]);
        assert!(
            registry
                .render_widget(
                    &working,
                    &inst,
                    &GlobalConfig::default(),
                    merge_eval.clone()
                )
                .is_hidden(),
            "{id} did not hide on MergeTargetHidden"
        );
    }

    // Check key state transitions across mock scenarios.
    let confirm_out = registry.render_widget(
        &MockScenario::ToolConfirm.build_context(),
        &WidgetInstance::new(widget_ids::TOOL_CONFIRMATION)
            .with_hide_when(vec![HideCondition::DefaultValue]),
        &GlobalConfig::default(),
        eval.clone(),
    );
    assert_eq!(confirm_out.plain_text(), "CONFIRM (run_command)");
    assert_eq!(
        confirm_out.as_segment().unwrap().severity,
        Severity::Warning
    );

    let idle_confirm = registry.render_widget(
        &idle,
        &WidgetInstance::new(widget_ids::TOOL_CONFIRMATION)
            .with_hide_when(vec![HideCondition::DefaultValue]),
        &GlobalConfig::default(),
        eval.clone(),
    );
    assert!(idle_confirm.is_hidden());

    // Render all Phase 2 widgets configured across all 6 Wave 2 built-in presets.
    for preset in builtin_presets() {
        for widget in preset
            .lines
            .iter()
            .flat_map(|line| line.widgets.iter())
            .chain(preset.title.iter().flat_map(|t| t.widgets.iter()))
        {
            if PHASE2_IDS.contains(&widget.widget_type.as_str()) {
                let mut globals = GlobalConfig::default();
                preset.visual_globals.apply_to(&mut globals);
                let out = registry.render_widget(&working, widget, &globals, eval.clone());
                assert_escape_free(
                    &out,
                    &format!("preset:{}:{}", preset.id, widget.widget_type),
                );
                assert!(
                    out.is_visible() || widget.widget_type == widget_ids::TOOL_CONFIRMATION,
                    "preset '{}' widget '{}' unexpectedly hidden in Working scenario",
                    preset.id,
                    widget.widget_type
                );
            }
        }
    }
}

#[test]
fn phase2_data_widgets_honor_configurable_labels_and_tool_confirmation_boundary() {
    let registry = WidgetRegistry::with_builtins();
    let working = MockScenario::Working.build_context();
    let confirm = MockScenario::ToolConfirm.build_context();
    let globals = GlobalConfig::default();
    let eval = RenderEvalOptions::default().with_home_dir("/Users/shyguy");

    // 16 data widgets support labels; tool_confirmation does not.
    for &id in PHASE2_IDS {
        let desc = registry.descriptor(id).unwrap();
        let expected_supports_label = id != widget_ids::TOOL_CONFIRMATION;
        assert_eq!(
            desc.capabilities.supports_label, expected_supports_label,
            "unexpected supports_label for {id}"
        );
    }

    // session_clock retired options.label descriptor but still honors legacy options.label and WidgetInstance.label.
    let clock_desc = registry.descriptor(widget_ids::SESSION_CLOCK).unwrap();
    assert!(!clock_desc.options.iter().any(|o| o.key == "label"));

    // subagents & memory defaults, custom overrides, explicit "" hiding, and raw suppression.
    assert_eq!(
        registry
            .render_widget(
                &working,
                &WidgetInstance::new(widget_ids::SUBAGENTS),
                &globals,
                eval.clone()
            )
            .plain_text(),
        "sub 1/2 (2)"
    );
    assert_eq!(
        registry
            .render_widget(
                &working,
                &WidgetInstance::new(widget_ids::SUBAGENTS).with_label("workers"),
                &globals,
                eval.clone()
            )
            .plain_text(),
        "workers 1/2 (2)"
    );
    assert_eq!(
        registry
            .render_widget(
                &working,
                &WidgetInstance::new(widget_ids::SUBAGENTS).with_label(""),
                &globals,
                eval.clone()
            )
            .plain_text(),
        "1/2 (2)"
    );

    assert_eq!(
        registry
            .render_widget(
                &working,
                &WidgetInstance::new(widget_ids::MEMORY),
                &globals,
                eval.clone()
            )
            .plain_text(),
        "RAM 18GiB/32GiB"
    );
    assert_eq!(
        registry
            .render_widget(
                &working,
                &WidgetInstance::new(widget_ids::MEMORY).with_label("mem"),
                &globals,
                eval.clone()
            )
            .plain_text(),
        "mem 18GiB/32GiB"
    );
    assert_eq!(
        registry
            .render_widget(
                &working,
                &WidgetInstance::new(widget_ids::MEMORY).with_label(""),
                &globals,
                eval.clone()
            )
            .plain_text(),
        "18GiB/32GiB"
    );

    // cli_version default "", show_product when no explicit label, explicit label/"" overrides show_product.
    let mut cli_inst = WidgetInstance::new(widget_ids::CLI_VERSION);
    cli_inst
        .options
        .insert("show_product".to_owned(), json!(true));
    assert_eq!(
        registry
            .render_widget(&working, &cli_inst, &globals, eval.clone())
            .plain_text(),
        "antigravity-cli v2.4.0"
    );
    assert_eq!(
        registry
            .render_widget(
                &working,
                &cli_inst.clone().with_label("agy"),
                &globals,
                eval.clone()
            )
            .plain_text(),
        "agy v2.4.0"
    );
    assert_eq!(
        registry
            .render_widget(&working, &cli_inst.with_label(""), &globals, eval.clone())
            .plain_text(),
        "v2.4.0"
    );

    // tool_confirmation keeps options.label as primary OutputSpan::value under raw = true and ignores WidgetInstance.label.
    let mut tc_inst = WidgetInstance::new(widget_ids::TOOL_CONFIRMATION).with_label("IGNORED");
    tc_inst.options.insert("label".to_owned(), json!("APPROVE"));
    tc_inst.raw = Some(true);
    let tc_out = registry.render_widget(&confirm, &tc_inst, &globals, eval);
    assert_eq!(tc_out.plain_text(), "APPROVE (run_command)");
    assert_eq!(tc_out.as_segment().unwrap().spans[0].role, SpanRole::Value);
}

struct TempCacheDir {
    path: PathBuf,
}

impl TempCacheDir {
    fn new(prefix: &str) -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "agy-statusline-{prefix}-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp cache dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempCacheDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn subagents_widget_renders_end_to_end_from_ingest_pipeline_with_dim_parens_and_all_modes() {
    let temp = TempCacheDir::new("subagents-e2e");
    let cache_dir = temp.path().join("cache");
    let registry = WidgetRegistry::with_builtins();
    let globals = GlobalConfig::default();
    let eval = RenderEvalOptions::default().with_home_dir("/Users/shyguy");

    let mut sub_inst = WidgetInstance::new(widget_ids::SUBAGENTS)
        .with_hide_when(vec![HideCondition::Zero, HideCondition::NoData]);
    sub_inst.dim_parens = Some(true);

    let cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![sub_inst.clone()],
            ..LineConfig::default()
        }],
        ..Config::default()
    };

    let t0 = 1_797_071_400_000_u64;
    let ingest = |subs: serde_json::Value, ts: u64| {
        let payload = serde_json::to_vec(&json!({
            "conversation_id": "conv-e2e-subagents",
            "agent_state": "WORKING",
            "subagents": subs,
        }))
        .unwrap();
        ingest_from_bytes(
            &payload,
            &cfg,
            RenderTarget::StatusLine,
            &IngestOptions {
                cache_dir: Some(cache_dir.clone()),
                now_epoch_ms: Some(ts),
                ..IngestOptions::default()
            },
        )
    };

    // Batch 1: 2 active workers -> "sub 2/2" (stale == 0 omitted).
    let ctx1 = ingest(
        json!([
            { "id": "w1", "role": "Planner", "state": "WORKING" },
            { "id": "w2", "role": "Builder", "state": "WORKING" }
        ]),
        t0,
    );
    let out1 = registry.render_widget(&ctx1, &sub_inst, &globals, eval.clone());
    assert_eq!(out1.plain_text(), "sub 2/2");

    // Batch 1 finishes -> archived 0/0 (2), still visible despite hide_when: [Zero, NoData].
    let ctx2 = ingest(json!([]), t0 + 1_000);
    let out2 = registry.render_widget(&ctx2, &sub_inst, &globals, eval.clone());
    assert_eq!(out2.plain_text(), "sub 0/0 (2)");
    assert_eq!(out2.as_segment().unwrap().severity, Severity::Normal);

    // Batch 2 spawns 1 active + 1 done -> "sub 1/2 (2)" with Paren/Muted spans dimmed by dim_parens.
    let ctx3 = ingest(
        json!([
            { "id": "w3", "role": "Reviewer", "state": "WORKING" },
            { "id": "w4", "role": "Runner", "state": "DONE" }
        ]),
        t0 + 2_000,
    );
    assert_eq!(
        ctx3.subagents_tracker,
        Some(SubagentsTrackerSnapshot {
            active: 1,
            total: 2,
            stale: 2,
        })
    );
    let out3 = registry.render_widget(&ctx3, &sub_inst, &globals, eval.clone());
    assert_eq!(out3.plain_text(), "sub 1/2 (2)");
    let seg3 = out3.as_segment().unwrap();
    assert_eq!(seg3.severity, Severity::Info);

    // Verify dim_parens dims Paren and Muted spans while keeping Value undimmed.
    let inherited = InheritedColors::default();
    let value_span = seg3
        .spans
        .iter()
        .find(|s| s.role == SpanRole::Value)
        .unwrap();
    let paren_span = seg3
        .spans
        .iter()
        .find(|s| s.role == SpanRole::Paren)
        .unwrap();
    let muted_span = seg3
        .spans
        .iter()
        .find(|s| s.role == SpanRole::Muted)
        .unwrap();
    assert!(!resolve_span_style(value_span, &sub_inst, &globals, inherited).dim);
    assert!(resolve_span_style(paren_span, &sub_inst, &globals, inherited).dim);
    assert!(resolve_span_style(muted_span, &sub_inst, &globals, inherited).dim);

    // Explicit legacy modes remain accurate against the same rolling RenderContext.
    for (mode, expected) in [
        ("active_total", "sub 1/2"),
        ("total", "sub 2"),
        ("active", "sub 1"),
        ("roles", "sub Reviewer, Runner"),
    ] {
        let mut mode_inst = sub_inst.clone();
        mode_inst.options.insert("mode".to_owned(), json!(mode));
        assert_eq!(
            registry
                .render_widget(&ctx3, &mode_inst, &globals, eval.clone())
                .plain_text(),
            expected,
            "mode={mode}"
        );
    }

    // Updated MockScenario expectations.
    assert_eq!(
        registry
            .render_widget(
                &MockScenario::HighContext.build_context(),
                &WidgetInstance::new(widget_ids::SUBAGENTS),
                &globals,
                eval.clone()
            )
            .plain_text(),
        "sub 2/3 (4)"
    );
    assert_eq!(
        registry
            .render_widget(
                &MockScenario::ToolConfirm.build_context(),
                &WidgetInstance::new(widget_ids::SUBAGENTS),
                &globals,
                eval
            )
            .plain_text(),
        "sub 1/1"
    );
}
