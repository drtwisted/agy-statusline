use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use agy_statusline::config::{
    Config, GlobalConfig, HideCondition, LineConfig, ThemeKind, TitleConfig, WidgetInstance,
    builtin_presets, widget_ids,
};
use agy_statusline::ingest::{
    DataDemand, GitCoreInfo, GitInfo, GitRemoteEndpoint, GitRemoteInfo, GitWorktreeInfo,
    PayloadDecodeStatus, RenderContext, RenderTarget, StdinPayload, TranscriptStart, VcsPayload,
    decode_stdin_payload,
};
use agy_statusline::widgets::{
    MOCK_NOW_EPOCH_MS, MockScenario, RenderEvalOptions, Severity, SpanRole, WidgetCategory,
    WidgetOutput, WidgetRegistry,
};
use serde_json::json;

const PHASE4_IDS: &[&str] = &[
    widget_ids::GIT_STATUS,
    widget_ids::GIT_BRANCH,
    widget_ids::GIT_CHANGES,
    widget_ids::GIT_WORKTREE,
    widget_ids::GIT_REMOTE,
    widget_ids::CUSTOM_TEXT,
    widget_ids::CUSTOM_SYMBOL,
    widget_ids::SEPARATOR,
    widget_ids::FLEX_SPACER,
    widget_ids::LINK,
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
            if let Some(url) = &span.hyperlink {
                assert!(
                    !url.chars().any(|ch| ch.is_ascii_control()),
                    "hyperlink {url:?} contains ASCII control character ({context_label})"
                );
            }
        }
        let plain = segment.plain_text();
        assert!(
            !plain.chars().any(|ch| ch.is_ascii_control()),
            "plain_text {plain:?} contains control chars ({context_label})"
        );
    }
}

#[test]
fn registry_has_exact_33_widget_one_to_one_parity_and_category_coverage() {
    let registry = WidgetRegistry::with_builtins();
    assert_eq!(widget_ids::ALL.len(), 33);
    assert_eq!(registry.len(), 33);

    let all_descriptors = registry.all_descriptors();
    assert_eq!(all_descriptors.len(), 33);

    let canonical_set: BTreeSet<&str> = widget_ids::ALL.iter().copied().collect();
    let registered_set: BTreeSet<&str> = all_descriptors.iter().map(|d| d.id).collect();
    assert_eq!(canonical_set.len(), 33);
    assert_eq!(registered_set, canonical_set);

    let mut display_names = BTreeSet::new();
    for &id in widget_ids::ALL {
        let desc = registry
            .descriptor(id)
            .unwrap_or_else(|| panic!("missing canonical widget {id}"));
        assert_eq!(desc.id, id);
        assert!(!desc.display_name.is_empty());
        assert!(!desc.description.is_empty());
        assert!(!desc.keywords.is_empty());
        assert!(
            display_names.insert(desc.display_name),
            "duplicate display_name {:?}",
            desc.display_name
        );
    }

    for &category in WidgetCategory::ALL {
        assert!(
            !registry.by_category(category).is_empty(),
            "category {category:?} should have at least one widget"
        );
    }
    assert_eq!(registry.by_category(WidgetCategory::GitVcs).len(), 5);
    assert_eq!(
        registry
            .by_category(WidgetCategory::LayoutComposition)
            .len(),
        5
    );

    assert!(
        registry
            .search("worktree")
            .iter()
            .any(|d| d.id == widget_ids::GIT_WORKTREE)
    );
    assert!(
        registry
            .search("hyperlink")
            .iter()
            .any(|d| d.id == widget_ids::LINK)
    );
    assert!(
        registry
            .search("spacer")
            .iter()
            .any(|d| d.id == widget_ids::FLEX_SPACER)
    );
}

#[test]
fn all_builtin_presets_resolve_every_widget_and_render_cleanly() {
    let registry = WidgetRegistry::with_builtins();
    let eval = RenderEvalOptions::default().with_home_dir("/Users/shyguy");
    let presets = builtin_presets();
    assert_eq!(presets.len(), 26);

    for scenario in [MockScenario::Idle, MockScenario::Working] {
        let ctx = scenario.build_context();
        for preset in &presets {
            assert!(
                preset.kind == ThemeKind::Color || !preset.lines.is_empty(),
                "non-color preset '{}' must define lines",
                preset.id
            );
            let mut preset_globals = GlobalConfig::default();
            preset.visual_globals.apply_to(&mut preset_globals);

            for widget in preset
                .lines
                .iter()
                .flat_map(|line| line.widgets.iter())
                .chain(preset.title.iter().flat_map(|title| title.widgets.iter()))
            {
                assert!(
                    registry.get(&widget.widget_type).is_some(),
                    "preset '{}' references unregistered widget '{}'",
                    preset.id,
                    widget.widget_type
                );
                let out = registry.render_widget(&ctx, widget, &preset_globals, eval.clone());
                assert_escape_free(
                    &out,
                    &format!("preset:{}:{scenario}:{}", preset.id, widget.widget_type),
                );
            }
        }
    }
}

#[test]
fn registry_demand_matches_data_demand_from_config_across_all_33_widgets_and_options() {
    let registry = WidgetRegistry::with_builtins();

    let mut cases: Vec<WidgetInstance> = widget_ids::ALL
        .iter()
        .map(|&id| WidgetInstance::new(id))
        .collect();

    for opt_key in ["show_diff_stats", "diff_stats"] {
        let mut status_no_diff = WidgetInstance::new(widget_ids::GIT_STATUS);
        status_no_diff
            .options
            .insert(opt_key.to_owned(), json!(false));
        cases.push(status_no_diff);

        let mut changes_no_diff = WidgetInstance::new(widget_ids::GIT_CHANGES);
        changes_no_diff
            .options
            .insert(opt_key.to_owned(), json!(false));
        cases.push(changes_no_diff);
    }

    let mut status_link = WidgetInstance::new(widget_ids::GIT_STATUS);
    status_link
        .options
        .insert("hyperlink".to_owned(), json!(true));
    cases.push(status_link);

    let mut branch_link = WidgetInstance::new(widget_ids::GIT_BRANCH);
    branch_link
        .options
        .insert("hyperlink".to_owned(), json!(true));
    cases.push(branch_link);

    for instance in &cases {
        let widget = registry
            .get(&instance.widget_type)
            .expect("canonical widget registered");

        let status_cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![instance.clone()],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        assert_eq!(
            widget.demand(instance),
            DataDemand::from_config(&status_cfg, RenderTarget::StatusLine),
            "widget.demand mismatch for {:?}",
            instance
        );
        assert_eq!(
            registry.demand_for_config(&status_cfg, RenderTarget::StatusLine),
            DataDemand::from_config(&status_cfg, RenderTarget::StatusLine),
        );

        let title_cfg = Config {
            lines: Vec::new(),
            title: TitleConfig {
                widgets: vec![instance.clone()],
                ..TitleConfig::default()
            },
            ..Config::default()
        };
        assert_eq!(
            registry.demand_for_config(&title_cfg, RenderTarget::Title),
            DataDemand::from_config(&title_cfg, RenderTarget::Title),
        );
    }

    // Aggregate config across all 33 widgets on StatusLine vs Title.
    let all_status_cfg = Config {
        lines: vec![LineConfig {
            widgets: widget_ids::ALL
                .iter()
                .map(|&id| WidgetInstance::new(id))
                .collect(),
            ..LineConfig::default()
        }],
        title: TitleConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::CUSTOM_TEXT),
                WidgetInstance::new(widget_ids::LINK),
            ],
            ..TitleConfig::default()
        },
        ..Config::default()
    };
    assert_eq!(
        registry.demand_for_config(&all_status_cfg, RenderTarget::StatusLine),
        DataDemand::from_config(&all_status_cfg, RenderTarget::StatusLine)
    );
    assert!(
        registry
            .demand_for_config(&all_status_cfg, RenderTarget::Title)
            .is_empty()
    );
}

#[test]
fn all_33_widgets_render_panic_and_escape_free_across_mocks_fixtures_and_empty_context() {
    let registry = WidgetRegistry::with_builtins();
    let globals = GlobalConfig::default();
    let eval = RenderEvalOptions::default().with_home_dir("/Users/shyguy");

    // 1. All 5 MockScenario states
    for &scenario in MockScenario::ALL {
        let ctx = scenario.build_context();
        for &id in widget_ids::ALL {
            let out =
                registry.render_widget(&ctx, &WidgetInstance::new(id), &globals, eval.clone());
            assert_escape_free(&out, &format!("mock:{scenario}:{id}"));
        }
    }

    // 2. All 12 canonical JSON payload fixtures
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
            created_at_epoch_ms: MOCK_NOW_EPOCH_MS - 120_000,
            raw: "2026-12-12T10:28:00Z".to_owned(),
        };

        for &id in widget_ids::ALL {
            let out =
                registry.render_widget(&ctx, &WidgetInstance::new(id), &globals, eval.clone());
            assert_escape_free(&out, &format!("fixture:{}:{id}", path.display()));
            if PHASE4_IDS.contains(&id)
                && matches!(
                    id,
                    widget_ids::GIT_STATUS
                        | widget_ids::GIT_BRANCH
                        | widget_ids::GIT_CHANGES
                        | widget_ids::GIT_WORKTREE
                        | widget_ids::GIT_REMOTE
                )
            {
                assert!(
                    out.is_hidden(),
                    "Git widget {id} must hide when fixture has git=None ({})",
                    path.display()
                );
            }
        }
    }

    // 3. Empty RenderContext::default()
    let empty_ctx = RenderContext::default();
    for &id in widget_ids::ALL {
        let out =
            registry.render_widget(&empty_ctx, &WidgetInstance::new(id), &globals, eval.clone());
        assert_escape_free(&out, &format!("empty:{id}"));
    }
}

#[test]
fn c1_git_status_branch_and_changes_cover_dirty_clean_detached_unborn_links_and_hiding() {
    let registry = WidgetRegistry::with_builtins();
    let globals = GlobalConfig::default();

    let working = MockScenario::Working.build_context();
    let idle = MockScenario::Idle.build_context();
    let error = MockScenario::Error.build_context();

    // git_status with icon, parens for diff stats, and opt-in hyperlink
    let mut status_inst = WidgetInstance::new(widget_ids::GIT_STATUS);
    status_inst.options.insert("icon".to_owned(), json!("🌿"));
    status_inst
        .options
        .insert("show_stash".to_owned(), json!(true));
    status_inst
        .options
        .insert("hyperlink".to_owned(), json!(true));
    let status_out = registry.render_widget(
        &working,
        &status_inst,
        &globals,
        RenderEvalOptions::default(),
    );
    assert_eq!(
        status_out.plain_text(),
        "🌿 feat/wave-5-widgets* +2 ~3 ?1 ^1 ↑2 ↓1 (+148 -29)"
    );
    let status_seg = status_out.as_segment().unwrap();
    assert_eq!(status_seg.severity, Severity::Warning);
    assert_eq!(status_seg.spans[0].role, SpanRole::Icon);
    assert_eq!(
        status_seg.spans[2].hyperlink.as_deref(),
        Some("https://github.com/shyguy/agy-statusline")
    );
    assert_eq!(
        status_seg
            .spans
            .iter()
            .filter(|s| s.role == SpanRole::Paren)
            .count(),
        2
    );

    // Raw mode drops icon prefix while keeping core git status
    status_inst.raw = Some(true);
    assert_eq!(
        registry
            .render_widget(
                &working,
                &status_inst,
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "feat/wave-5-widgets* +2 ~3 ?1 ^1 ↑2 ↓1 (+148 -29)"
    );

    // Conflict escalates severity to Critical
    let error_status = registry.render_widget(
        &error,
        &WidgetInstance::new(widget_ids::GIT_STATUS),
        &globals,
        RenderEvalOptions::default(),
    );
    assert_eq!(
        error_status.as_segment().unwrap().severity,
        Severity::Critical
    );

    // git_branch opt-in hyperlink and clean/dirty states
    let mut branch_inst = WidgetInstance::new(widget_ids::GIT_BRANCH);
    assert_eq!(
        registry
            .render_widget(&idle, &branch_inst, &globals, RenderEvalOptions::default())
            .plain_text(),
        "main"
    );
    branch_inst
        .options
        .insert("hyperlink".to_owned(), json!(true));
    let branch_working = registry.render_widget(
        &working,
        &branch_inst,
        &globals,
        RenderEvalOptions::default(),
    );
    assert_eq!(branch_working.plain_text(), "feat/wave-5-widgets* ↑2 ↓1");
    assert_eq!(
        branch_working.as_segment().unwrap().spans[0]
            .hyperlink
            .as_deref(),
        Some("https://github.com/shyguy/agy-statusline")
    );

    // Unborn repository branch fallback
    let unborn_ctx = RenderContext {
        git: Some(GitInfo {
            core: Some(GitCoreInfo::default()),
            ..GitInfo::default()
        }),
        ..RenderContext::default()
    };
    assert_eq!(
        registry
            .render_widget(
                &unborn_ctx,
                &WidgetInstance::new(widget_ids::GIT_BRANCH),
                &globals,
                RenderEvalOptions::default(),
            )
            .plain_text(),
        "(unborn)"
    );

    // git_changes dirty vs clean vs Zero/DefaultValue/NoVcs hiding
    let changes_inst = WidgetInstance::new(widget_ids::GIT_CHANGES);
    let changes_out = registry.render_widget(
        &working,
        &changes_inst,
        &globals,
        RenderEvalOptions::default(),
    );
    assert_eq!(changes_out.plain_text(), "+2 ~3 ?1 (+148 -29)");
    assert_eq!(
        changes_out
            .as_segment()
            .unwrap()
            .spans
            .iter()
            .filter(|s| s.role == SpanRole::Paren)
            .count(),
        2
    );

    assert_eq!(
        registry
            .render_widget(&idle, &changes_inst, &globals, RenderEvalOptions::default())
            .plain_text(),
        "clean"
    );
    for cond in [
        HideCondition::Zero,
        HideCondition::DefaultValue,
        HideCondition::Empty,
    ] {
        assert!(
            registry
                .render_widget(
                    &idle,
                    &changes_inst.clone().with_hide_when(vec![cond]),
                    &globals,
                    RenderEvalOptions::default(),
                )
                .is_hidden()
        );
    }

    // Explicit non-Git VCS hides with NoVcs even if a synthetic snapshot is attached
    let mut jj_ctx = working.clone();
    jj_ctx.payload.vcs = Some(VcsPayload {
        vcs_type: Some("jj".to_owned()),
        ..VcsPayload::default()
    });
    for &id in &[
        widget_ids::GIT_STATUS,
        widget_ids::GIT_BRANCH,
        widget_ids::GIT_CHANGES,
    ] {
        assert!(
            registry
                .render_widget(
                    &jj_ctx,
                    &WidgetInstance::new(id).with_hide_when(vec![HideCondition::NoVcs]),
                    &globals,
                    RenderEvalOptions::default(),
                )
                .is_hidden()
        );
    }
}

#[test]
fn c2_and_c3_git_worktree_and_git_remote_cover_options_and_sanitization() {
    let registry = WidgetRegistry::with_builtins();
    let globals = GlobalConfig::default();
    let idle = MockScenario::Idle.build_context();
    let working = MockScenario::Working.build_context();

    // Primary worktree triggers DefaultValue / Empty when only_linked = true
    let wt_default = WidgetInstance::new(widget_ids::GIT_WORKTREE);
    assert!(
        registry
            .render_widget(
                &idle,
                &wt_default
                    .clone()
                    .with_hide_when(vec![HideCondition::DefaultValue]),
                &globals,
                RenderEvalOptions::default(),
            )
            .is_hidden()
    );

    let mut wt_show_main = wt_default.clone();
    wt_show_main
        .options
        .insert("only_linked".to_owned(), json!(false));
    wt_show_main
        .options
        .insert("show_count".to_owned(), json!(false));
    assert_eq!(
        registry
            .render_widget(&idle, &wt_show_main, &globals, RenderEvalOptions::default())
            .plain_text(),
        "wt agy-statusline"
    );

    let wt_working = registry.render_widget(
        &working,
        &wt_default,
        &globals,
        RenderEvalOptions::default(),
    );
    assert_eq!(wt_working.plain_text(), "wt wt-wave5 (2)");
    assert_eq!(wt_working.as_segment().unwrap().severity, Severity::Info);

    // git_remote host, upstream target, fork suppression, and hyperlink toggle
    let mut remote_inst = WidgetInstance::new(widget_ids::GIT_REMOTE);
    remote_inst
        .options
        .insert("show_host".to_owned(), json!(true));
    let remote_out = registry.render_widget(
        &working,
        &remote_inst,
        &globals,
        RenderEvalOptions::default(),
    );
    assert_eq!(
        remote_out.plain_text(),
        "github.com/shyguy/agy-statusline (fork: drtwisted/agy-statusline)"
    );
    assert_eq!(
        remote_out.as_segment().unwrap().spans[0]
            .hyperlink
            .as_deref(),
        Some("https://github.com/shyguy/agy-statusline")
    );

    remote_inst
        .options
        .insert("target".to_owned(), json!("upstream"));
    remote_inst
        .options
        .insert("show_fork".to_owned(), json!(false));
    remote_inst
        .options
        .insert("hyperlink".to_owned(), json!(false));
    let upstream_out = registry.render_widget(
        &working,
        &remote_inst,
        &globals,
        RenderEvalOptions::default(),
    );
    assert_eq!(
        upstream_out.plain_text(),
        "github.com/drtwisted/agy-statusline"
    );
    assert!(
        upstream_out.as_segment().unwrap().spans[0]
            .hyperlink
            .is_none()
    );

    // Control characters inside Git remote web_url are stripped cleanly
    let mut dirty_url_ctx = RenderContext {
        git: Some(GitInfo {
            worktree: Some(GitWorktreeInfo::default()),
            remote: Some(GitRemoteInfo {
                origin: Some(GitRemoteEndpoint {
                    name: "origin".to_owned(),
                    raw_url: "https://github.com/org/repo.git".to_owned(),
                    host: Some("github.com".to_owned()),
                    owner: Some("org".to_owned()),
                    repo: Some("repo".to_owned()),
                    web_url: Some("https://github.com/org/repo\x07\x1b[31m".to_owned()),
                }),
                upstream: None,
                is_fork: false,
            }),
            core: None,
        }),
        ..RenderContext::default()
    };
    let sanitized_remote = registry.render_widget(
        &dirty_url_ctx,
        &WidgetInstance::new(widget_ids::GIT_REMOTE),
        &globals,
        RenderEvalOptions::default(),
    );
    assert_escape_free(&sanitized_remote, "dirty_url_remote");
    assert_eq!(
        sanitized_remote.as_segment().unwrap().spans[0]
            .hyperlink
            .as_deref(),
        Some("https://github.com/org/repo[31m")
    );

    dirty_url_ctx.git = None;
    assert!(
        registry
            .render_widget(
                &dirty_url_ctx,
                &WidgetInstance::new(widget_ids::GIT_REMOTE)
                    .with_hide_when(vec![HideCondition::NoVcs]),
                &globals,
                RenderEvalOptions::default(),
            )
            .is_hidden()
    );
}

#[test]
fn d1_d2_d3_layout_and_link_primitives_sanitise_controls_and_degrade_plain_text() {
    let registry = WidgetRegistry::with_builtins();
    let idle = MockScenario::Idle.build_context();
    let globals = GlobalConfig::default();

    // custom_text
    let mut text = WidgetInstance::new(widget_ids::CUSTOM_TEXT);
    text.options
        .insert("text".to_owned(), json!("build\x1b[32m ok\x07"));
    let text_out = registry.render_widget(&idle, &text, &globals, RenderEvalOptions::default());
    assert_escape_free(&text_out, "custom_text");
    assert_eq!(text_out.plain_text(), "build[32m ok");

    // custom_symbol
    let mut sym = WidgetInstance::new(widget_ids::CUSTOM_SYMBOL);
    sym.options.insert("symbol".to_owned(), json!("◆\x07"));
    let sym_out = registry.render_widget(&idle, &sym, &globals, RenderEvalOptions::default());
    assert_escape_free(&sym_out, "custom_symbol");
    assert_eq!(sym_out.plain_text(), "◆");

    // separator
    let mut sep = WidgetInstance::new(widget_ids::SEPARATOR);
    sep.options.insert("text".to_owned(), json!(" • "));
    let sep_out = registry.render_widget(&idle, &sep, &globals, RenderEvalOptions::default());
    assert!(sep_out.as_segment().unwrap().is_separator);
    assert_eq!(sep_out.plain_text(), " • ");

    // flex_spacer + Idle / MergeTargetHidden hiding
    let spacer = WidgetInstance::new(widget_ids::FLEX_SPACER);
    assert!(
        registry
            .render_widget(&idle, &spacer, &globals, RenderEvalOptions::default())
            .is_flex_spacer()
    );
    assert!(
        registry
            .render_widget(
                &idle,
                &spacer.clone().with_hide_when(vec![HideCondition::Idle]),
                &globals,
                RenderEvalOptions::default(),
            )
            .is_hidden()
    );

    // link with OSC 8 sanitization and --title plain_text() degradation
    let mut link = WidgetInstance::new(widget_ids::LINK);
    link.options.insert(
        "url".to_owned(),
        json!("https://docs.rs/agy-statusline\x1b]8;;\x07"),
    );
    let host_out = registry.render_widget(&idle, &link, &globals, RenderEvalOptions::default());
    assert_escape_free(&host_out, "link_host_fallback");
    assert_eq!(host_out.plain_text(), "docs.rs/agy-statusline]8;;");
    assert_eq!(
        host_out.as_segment().unwrap().spans[0].hyperlink.as_deref(),
        Some("https://docs.rs/agy-statusline]8;;")
    );

    link.options
        .insert("label".to_owned(), json!("Docs\x1b[1m"));
    let label_out = registry.render_widget(&idle, &link, &globals, RenderEvalOptions::default());
    assert_escape_free(&label_out, "link_labeled");
    assert_eq!(label_out.plain_text(), "Docs[1m");
    assert_eq!(
        label_out.as_segment().unwrap().spans[0]
            .hyperlink
            .as_deref(),
        Some("https://docs.rs/agy-statusline]8;;")
    );

    // Idle condition hides custom primitives when configured
    let idle_payload = StdinPayload {
        agent_state: Some("IDLE".to_owned()),
        ..StdinPayload::default()
    };
    let idle_ctx = RenderContext::new(idle_payload, PayloadDecodeStatus::Valid, MOCK_NOW_EPOCH_MS);
    assert!(
        registry
            .render_widget(
                &idle_ctx,
                &link.with_hide_when(vec![HideCondition::Idle]),
                &globals,
                RenderEvalOptions::default(),
            )
            .is_hidden()
    );
}

#[test]
fn phase4_git_and_layout_widgets_label_classification_and_raw_semantics() {
    let registry = WidgetRegistry::with_builtins();
    let working = MockScenario::Working.build_context();
    let globals = GlobalConfig::default();

    for &id in &[
        widget_ids::GIT_STATUS,
        widget_ids::GIT_BRANCH,
        widget_ids::GIT_CHANGES,
        widget_ids::GIT_WORKTREE,
        widget_ids::GIT_REMOTE,
    ] {
        assert!(
            registry.descriptor(id).unwrap().capabilities.supports_label,
            "{id} must support configurable labels"
        );
    }

    for &id in &[
        widget_ids::CUSTOM_TEXT,
        widget_ids::CUSTOM_SYMBOL,
        widget_ids::SEPARATOR,
        widget_ids::FLEX_SPACER,
        widget_ids::LINK,
    ] {
        assert!(
            !registry.descriptor(id).unwrap().capabilities.supports_label,
            "{id} must keep supports_label = false"
        );
    }

    assert_eq!(
        registry
            .render_widget(
                &working,
                &WidgetInstance::new(widget_ids::GIT_WORKTREE),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "wt wt-wave5 (2)"
    );
    assert_eq!(
        registry
            .render_widget(
                &working,
                &WidgetInstance::new(widget_ids::GIT_WORKTREE).with_label("tree"),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "tree wt-wave5 (2)"
    );
    assert_eq!(
        registry
            .render_widget(
                &working,
                &WidgetInstance::new(widget_ids::GIT_WORKTREE).with_label(""),
                &globals,
                RenderEvalOptions::default()
            )
            .plain_text(),
        "wt-wave5 (2)"
    );

    let mut link = WidgetInstance::new(widget_ids::LINK).with_label("IGNORED");
    link.options
        .insert("url".to_owned(), json!("https://example.com"));
    link.options.insert("label".to_owned(), json!("Docs"));
    link.raw = Some(true);
    let link_out = registry.render_widget(&working, &link, &globals, RenderEvalOptions::default());
    assert_eq!(link_out.plain_text(), "Docs");
    assert_eq!(
        link_out.as_segment().unwrap().spans[0].role,
        SpanRole::Value
    );
}

#[test]
fn audit_all_33_builtin_widgets_label_classification_defaults_and_precedence() {
    let registry = WidgetRegistry::with_builtins();
    let working = MockScenario::Working.build_context();
    let confirm = MockScenario::ToolConfirm.build_context();
    let globals = GlobalConfig::default();
    let eval = RenderEvalOptions::default().with_home_dir("/Users/shyguy");

    let non_label_ids: BTreeSet<&str> = [
        widget_ids::TOOL_CONFIRMATION,
        widget_ids::CUSTOM_TEXT,
        widget_ids::CUSTOM_SYMBOL,
        widget_ids::SEPARATOR,
        widget_ids::FLEX_SPACER,
        widget_ids::LINK,
    ]
    .into_iter()
    .collect();
    assert_eq!(non_label_ids.len(), 6);

    let mut label_capable_count = 0usize;
    let mut non_label_count = 0usize;

    for &id in widget_ids::ALL {
        let widget = registry
            .get(id)
            .unwrap_or_else(|| panic!("missing widget {id}"));
        let desc = widget.descriptor();
        let expected_supports_label = !non_label_ids.contains(id);
        assert_eq!(
            desc.capabilities.supports_label, expected_supports_label,
            "supports_label mismatch for {id}"
        );
        if desc.capabilities.supports_label {
            label_capable_count += 1;
        } else {
            non_label_count += 1;
        }

        // Retired options.label on context_window and session_clock; retained on tool_confirmation and link.
        let has_label_option = desc.options.iter().any(|opt| opt.key == "label");
        let expected_label_option = matches!(id, widget_ids::TOOL_CONFIRMATION | widget_ids::LINK);
        assert_eq!(
            has_label_option, expected_label_option,
            "options.label descriptor mismatch for {id}"
        );

        // Exact default_label values across all 33 widgets.
        let base = WidgetInstance::new(id);
        let expected_default = match id {
            widget_ids::SUBAGENTS => "sub",
            widget_ids::MEMORY => "RAM",
            widget_ids::CONTEXT_WINDOW => "ctx",
            widget_ids::QUOTA => "5h",
            widget_ids::GIT_WORKTREE => "wt",
            _ => "",
        };
        assert_eq!(
            widget.default_label(&base),
            expected_default,
            "default_label mismatch for {id}"
        );
    }

    assert_eq!(label_capable_count, 27);
    assert_eq!(non_label_count, 6);

    // All 5 tokens mode-aware default labels.
    let tokens_widget = registry.get(widget_ids::TOKENS).unwrap();
    for (mode, expected_default) in [
        ("split", ""),
        ("total", "tok"),
        ("input", "in"),
        ("output", "out"),
        ("cached", "cached"),
    ] {
        let mut inst = WidgetInstance::new(widget_ids::TOKENS);
        inst.options.insert("mode".to_owned(), json!(mode));
        assert_eq!(
            tokens_widget.default_label(&inst),
            expected_default,
            "tokens default_label mismatch for mode={mode}"
        );
    }

    // Uniform runtime behavior across all 33 widgets:
    // custom label, control-char sanitization, explicit Some(""), legacy options.label fallback, raw = true.
    for &id in widget_ids::ALL {
        let mut base = WidgetInstance::new(id);
        if id == widget_ids::CUSTOM_TEXT {
            base.options.insert("text".to_owned(), json!("note"));
        } else if id == widget_ids::LINK {
            base.options
                .insert("url".to_owned(), json!("https://example.com"));
            base.options.insert("label".to_owned(), json!("Visible"));
        } else if id == widget_ids::TOOL_CONFIRMATION {
            base.options.insert("label".to_owned(), json!("Alert"));
        }

        let ctx = if id == widget_ids::TOOL_CONFIRMATION {
            &confirm
        } else {
            &working
        };

        if non_label_ids.contains(id) {
            let ignored = base.clone().with_label("IGNORED\x1b[31m");
            let out = registry.render_widget(ctx, &ignored, &globals, eval.clone());
            assert_escape_free(&out, &format!("non_label:{id}"));
            assert!(
                !out.plain_text().contains("IGNORED"),
                "{id} must ignore WidgetInstance.label"
            );

            if matches!(id, widget_ids::TOOL_CONFIRMATION | widget_ids::LINK) {
                let mut raw_inst = ignored;
                raw_inst.raw = Some(true);
                let raw_out = registry.render_widget(ctx, &raw_inst, &globals, eval.clone());
                let expected_content = if id == widget_ids::LINK {
                    "Visible"
                } else {
                    "Alert"
                };
                assert!(
                    raw_out.plain_text().contains(expected_content),
                    "{id} must keep options.label content under raw=true, got {:?}",
                    raw_out.plain_text()
                );
                assert_eq!(raw_out.as_segment().unwrap().spans[0].role, SpanRole::Value);
            }
            continue;
        }

        // Data widget: custom label + ASCII control sanitization.
        let custom = base.clone().with_label("  TAG\x1b[31m\x07  ");
        let custom_out = registry.render_widget(ctx, &custom, &globals, eval.clone());
        assert_escape_free(&custom_out, &format!("custom:{id}"));
        let custom_seg = custom_out
            .as_segment()
            .unwrap_or_else(|| panic!("{id} must be visible in working context"));
        assert_eq!(custom_seg.spans[0].role, SpanRole::Label, "{id} span[0]");
        assert_eq!(custom_seg.spans[0].text, "TAG[31m", "{id} sanitized label");
        assert_eq!(custom_seg.spans[1].role, SpanRole::Normal, "{id} span[1]");
        assert_eq!(custom_seg.spans[1].text, " ", "{id} spacer");

        // Data widget: legacy options.label fallback when WidgetInstance.label is None.
        let mut legacy = base.clone();
        legacy.options.insert("label".to_owned(), json!("LEG"));
        let legacy_out = registry.render_widget(ctx, &legacy, &globals, eval.clone());
        assert_escape_free(&legacy_out, &format!("legacy:{id}"));
        let legacy_seg = legacy_out.as_segment().unwrap();
        assert_eq!(legacy_seg.spans[0].role, SpanRole::Label, "{id} legacy");
        assert_eq!(legacy_seg.spans[0].text, "LEG", "{id} legacy text");
        assert_eq!(legacy_seg.spans[1].text, " ", "{id} legacy spacer");

        // Data widget: explicit Some("") hides default and legacy options.label without enabling raw mode.
        let hidden_label = legacy.clone().with_label("");
        let hidden_out = registry.render_widget(ctx, &hidden_label, &globals, eval.clone());
        assert_escape_free(&hidden_out, &format!("hidden_label:{id}"));
        assert!(
            !hidden_out.plain_text().starts_with("LEG "),
            "{id} explicit Some(\"\") must override legacy options.label"
        );
        assert!(
            !hidden_out.plain_text().starts_with("sub ")
                && !hidden_out.plain_text().starts_with("RAM ")
                && !hidden_out.plain_text().starts_with("ctx ")
                && !hidden_out.plain_text().starts_with("wt "),
            "{id} explicit Some(\"\") must hide default prefix, got {:?}",
            hidden_out.plain_text()
        );

        // Data widget: raw = true suppresses custom/default prefix labels.
        let mut raw_inst = custom;
        raw_inst.raw = Some(true);
        let raw_out = registry.render_widget(ctx, &raw_inst, &globals, eval.clone());
        assert_escape_free(&raw_out, &format!("raw:{id}"));
        assert!(
            !raw_out.plain_text().contains("TAG[31m"),
            "{id} raw=true must suppress prefix label, got {:?}",
            raw_out.plain_text()
        );
    }
}

#[test]
fn subagents_catalog_metadata_demand_and_mock_scenarios_cover_active_total_stale() {
    let registry = WidgetRegistry::with_builtins();
    let globals = GlobalConfig::default();
    let eval = RenderEvalOptions::default();

    let desc = registry
        .descriptor(widget_ids::SUBAGENTS)
        .expect("subagents descriptor");
    assert!(desc.capabilities.supports_dim_parens);

    let mode_opt = desc
        .options
        .iter()
        .find(|o| o.key == "mode")
        .expect("subagents mode option");
    assert_eq!(
        mode_opt.default,
        agy_statusline::widgets::OptionDefault::Text("active_total_stale")
    );
    match mode_opt.kind {
        agy_statusline::widgets::OptionKind::Enum { variants } => {
            let values: Vec<&str> = variants.iter().map(|v| v.value).collect();
            assert_eq!(
                values,
                vec![
                    "active_total_stale",
                    "active_total",
                    "total",
                    "active",
                    "roles",
                ]
            );
        }
        other => panic!("expected Enum option kind for subagents.mode, got {other:?}"),
    }

    let inst = WidgetInstance::new(widget_ids::SUBAGENTS);
    assert!(
        registry
            .get(widget_ids::SUBAGENTS)
            .unwrap()
            .demand(&inst)
            .subagents_tracker
    );

    assert_eq!(
        registry
            .render_widget(
                &MockScenario::Working.build_context(),
                &inst,
                &globals,
                eval.clone()
            )
            .plain_text(),
        "sub 1/2 (2)"
    );
    assert_eq!(
        registry
            .render_widget(
                &MockScenario::HighContext.build_context(),
                &inst,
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
                &inst,
                &globals,
                eval
            )
            .plain_text(),
        "sub 1/1"
    );
}
