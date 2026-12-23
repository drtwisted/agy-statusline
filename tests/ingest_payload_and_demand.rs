mod harness;

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use agy_statusline::config::{Config, LineConfig, TitleConfig, WidgetInstance, widget_ids};
use agy_statusline::ingest::{
    Collector, CollectorInput, DataDemand, GitEligibility, PayloadDecodeStatus, RenderContext,
    RenderTarget, StdinPayload, SubagentPayload, SubagentsTrackerSnapshot, TranscriptStart,
    VcsPayload, advance_subagents_tracker, check_git_eligibility, decode_stdin_payload,
    is_subagent_active,
};
use serde_json::{Value, json};

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock must be after UNIX_EPOCH")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "agy-statusline-ingest-{label}-{}-{nanos}",
        std::process::id()
    ))
}

struct TestPrCollector;

impl Collector for TestPrCollector {
    fn id(&self) -> &'static str {
        "pr_status"
    }

    fn collect(&self, input: &CollectorInput<'_>) -> Option<Value> {
        Some(json!({
            "session": input.payload.session_id,
            "cwd": input.effective_cwd,
            "now": input.now_epoch_ms,
        }))
    }
}

#[test]
fn decodes_all_twelve_canonical_payload_fixtures_and_preserves_unknown_fields() {
    let names = harness::all_payload_fixture_names();
    assert_eq!(names.len(), 12);

    let mut decoded = std::collections::BTreeMap::new();
    for name in names {
        let bytes = harness::read_payload_fixture(name);
        let result = decode_stdin_payload(&bytes);
        assert_eq!(
            result.status,
            PayloadDecodeStatus::Valid,
            "fixture {name} must decode with Valid status"
        );
        decoded.insert(*name, result.payload);
    }

    let idle = &decoded["idle.json"];
    assert_eq!(idle.session_id.as_deref(), Some("sess-idle-001"));
    assert_eq!(idle.agent_state.as_deref(), Some("IDLE"));
    assert_eq!(idle.terminal_width, Some(120));
    assert_eq!(
        idle.model.as_ref().and_then(|m| m.id.as_deref()),
        Some("gemini-2.5-pro")
    );
    assert_eq!(
        idle.vcs.as_ref().and_then(|v| v.vcs_type.as_deref()),
        Some("git")
    );

    let working = &decoded["working.json"];
    assert_eq!(working.agent_state.as_deref(), Some("WORKING"));
    assert_eq!(working.subagents.len(), 2);
    assert_eq!(
        working.subagents[0].role.as_deref(),
        Some("Codebase Researcher")
    );
    assert_eq!(
        working.effective_cwd(),
        Some("/Users/shyguy/playground/agy-statusline/src")
    );

    let tool_use = &decoded["tool_use.json"];
    assert_eq!(tool_use.agent_state.as_deref(), Some("TOOL_USE"));
    assert_eq!(
        tool_use
            .agent
            .as_ref()
            .and_then(|a| a.current_tool.as_deref()),
        Some("run_command")
    );

    let confirm = &decoded["tool_confirmation_pending.json"];
    assert_eq!(confirm.tool_confirmation_pending, Some(true));
    assert_eq!(confirm.pending_input_count, Some(1));
    assert_eq!(confirm.cycle_mode.as_deref(), Some("ask"));
    assert_eq!(
        confirm.sandbox.as_ref().and_then(|sb| sb.as_str()),
        Some("read-only")
    );

    let error = &decoded["error.json"];
    assert_eq!(error.agent_state.as_deref(), Some("ERROR"));
    assert_eq!(error.exceeds_200k_tokens, Some(true));
    assert_eq!(
        error
            .agent
            .as_ref()
            .and_then(|a| a.error_message.as_deref()),
        Some("Upstream tool execution timed out")
    );
    assert_eq!(error.vim.as_ref().and_then(|v| v.enabled), Some(true));
    assert_eq!(
        error.vim.as_ref().and_then(|v| v.mode.as_deref()),
        Some("NORMAL")
    );

    let narrow = &decoded["narrow_terminal_40.json"];
    assert_eq!(narrow.terminal_width, Some(40));

    let wide = &decoded["wide_terminal_160.json"];
    assert_eq!(wide.terminal_width, Some(160));
    assert_eq!(wide.subagents.len(), 3);
    assert_eq!(wide.quota.len(), 2);

    let minimal = &decoded["minimal_omitted_fields.json"];
    assert_eq!(minimal.session_id.as_deref(), Some("sess-minimal-008"));
    assert_eq!(minimal.agent_state.as_deref(), Some("IDLE"));
    assert_eq!(minimal.terminal_width, None);
    assert!(minimal.quota.is_empty());
    assert!(minimal.subagents.is_empty());
    assert!(minimal.vcs.is_none());

    let jj = &decoded["non_git_vcs_jj.json"];
    assert_eq!(
        jj.vcs.as_ref().and_then(|v| v.vcs_type.as_deref()),
        Some("jj")
    );
    assert_eq!(jj.extra.get("future_flag"), Some(&json!(true)));
    assert_eq!(
        jj.extra.get("future_telemetry"),
        Some(&json!({ "schema_revision": 42 }))
    );
    assert_eq!(
        jj.vcs
            .as_ref()
            .and_then(|v| v.extra.get("future_revision_id")),
        Some(&json!("rlvkpnrzqnoowmst"))
    );
    assert_eq!(
        jj.model
            .as_ref()
            .and_then(|m| m.extra.get("future_capability")),
        Some(&json!("native-tool-streaming"))
    );

    let hg = &decoded["non_git_vcs_hg.json"];
    assert_eq!(
        hg.vcs.as_ref().and_then(|v| v.vcs_type.as_deref()),
        Some("hg")
    );
    assert_eq!(hg.extra.get("future_flag"), Some(&json!(false)));
    assert_eq!(
        hg.extra.get("future_client_hints"),
        Some(&json!({ "supports_osc8": true }))
    );
    assert_eq!(
        hg.vcs.as_ref().and_then(|v| v.extra.get("future_bookmark")),
        Some(&json!("default"))
    );
    assert_eq!(
        hg.model
            .as_ref()
            .and_then(|m| m.extra.get("future_capability")),
        Some(&json!("adaptive-thinking"))
    );

    let quota_cost = &decoded["quota_buckets_and_cost.json"];
    assert_eq!(quota_cost.quota.len(), 3);
    assert_eq!(
        quota_cost
            .quota
            .get("claude-opus-4-1")
            .and_then(|q| q.extra.get("future_burst_limit")),
        Some(&json!(50))
    );
    assert_eq!(
        quota_cost
            .quota
            .get("gemini-2.5-flash")
            .and_then(|q| q.disabled),
        Some(true)
    );
    assert_eq!(
        quota_cost.cost.as_ref().and_then(|c| c.total_usd),
        Some(4.86)
    );

    let agy_live = &decoded["antigravity_live_quota.json"];
    assert_eq!(agy_live.product.as_deref(), Some("antigravity"));
    assert_eq!(agy_live.plan_tier.as_deref(), Some("Google AI Ultra"));
    assert_eq!(
        agy_live.model.as_ref().and_then(|m| m.id.as_deref()),
        Some("Gemini 4 Hydrogen (Low)")
    );
    assert_eq!(agy_live.terminal_width, Some(96));
    assert_eq!(agy_live.quota.len(), 4);
    assert!(agy_live.quota.contains_key("gemini-5h"));
    assert!(agy_live.quota.contains_key("gemini-weekly"));
    assert!(agy_live.quota.contains_key("3p-5h"));
    assert!(agy_live.quota.contains_key("3p-weekly"));
    assert_eq!(
        quota_cost.cost.as_ref().and_then(|c| c.subagent_usd),
        Some(1.24)
    );
    assert_eq!(
        quota_cost.cost.as_ref().and_then(|c| c.estimated),
        Some(true)
    );
    assert_eq!(
        quota_cost.extra.get("future_billing_cycle"),
        Some(&json!("2026-12"))
    );
}

#[test]
fn handles_null_collection_fields_empty_stdin_and_malformed_inputs() {
    let null_collections = br#"{
        "session_id": "sess-nulls",
        "subagents": null,
        "quota": null,
        "model": null
    }"#;
    let decoded = decode_stdin_payload(null_collections);
    assert_eq!(decoded.status, PayloadDecodeStatus::Valid);
    assert!(decoded.payload.subagents.is_empty());
    assert!(decoded.payload.quota.is_empty());
    assert_eq!(decoded.payload.model, None);

    let empty = decode_stdin_payload(b"   \n\t ");
    assert_eq!(empty.status, PayloadDecodeStatus::EmptyInput);
    assert_eq!(empty.payload, StdinPayload::default());

    for invalid in [
        b"[]".as_slice(),
        b"\"hello\"".as_slice(),
        b"{not json".as_slice(),
    ] {
        let malformed = decode_stdin_payload(invalid);
        assert!(matches!(
            malformed.status,
            PayloadDecodeStatus::Malformed { .. }
        ));
        assert_eq!(malformed.payload, StdinPayload::default());
    }
}

#[test]
fn render_context_supports_effective_cwd_and_v2_collector_extensions() {
    let bytes = harness::read_payload_fixture("working.json");
    let decoded = decode_stdin_payload(&bytes);
    let mut ctx = RenderContext::from_decode_result(decoded, 1_765_488_510_000);

    assert_eq!(ctx.payload_status, PayloadDecodeStatus::Valid);
    assert_eq!(ctx.transcript_start, TranscriptStart::Pending);
    assert_eq!(
        ctx.effective_cwd(),
        Some("/Users/shyguy/playground/agy-statusline/src")
    );

    assert!(ctx.collect_extension(&TestPrCollector));
    assert_eq!(
        ctx.extension("pr_status"),
        Some(&json!({
            "session": "sess-working-002",
            "cwd": "/Users/shyguy/playground/agy-statusline/src",
            "now": 1_765_488_510_000_u64,
        }))
    );
}

#[test]
fn data_demand_scopes_status_line_vs_title_respects_diff_opt_out_and_merges() {
    let config = Config {
        lines: vec![LineConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::GIT_STATUS),
                WidgetInstance::new(widget_ids::GIT_WORKTREE),
                WidgetInstance::new(widget_ids::GIT_REMOTE),
                WidgetInstance::new(widget_ids::SESSION_CLOCK),
                WidgetInstance::new(widget_ids::MEMORY),
                WidgetInstance::new(widget_ids::SUBAGENTS),
            ],
            ..LineConfig::default()
        }],
        title: TitleConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::SESSION_INFO),
                WidgetInstance::new(widget_ids::MODEL),
            ],
            ..TitleConfig::default()
        },
        ..Config::default()
    };

    let status_demand = DataDemand::from_config(&config, RenderTarget::StatusLine);
    assert!(status_demand.transcript_start);
    assert!(status_demand.git_core);
    assert!(status_demand.git_diff_stats);
    assert!(status_demand.git_worktree);
    assert!(status_demand.git_remote);
    assert!(status_demand.memory);
    assert!(status_demand.subagents_tracker);

    let title_demand = DataDemand::from_config(&config, RenderTarget::Title);
    assert!(title_demand.is_empty());
    assert!(!title_demand.needs_any_git());

    let mut no_diff_git = WidgetInstance::new(widget_ids::GIT_STATUS);
    no_diff_git
        .options
        .insert("show_diff_stats".to_owned(), json!(false));
    let no_diff_config = Config {
        lines: vec![LineConfig {
            widgets: vec![no_diff_git],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    let mut demand = DataDemand::from_config(&no_diff_config, RenderTarget::StatusLine);
    assert!(demand.git_core);
    assert!(!demand.git_diff_stats);

    demand.merge(&DataDemand {
        memory: true,
        subagents_tracker: true,
        custom_collectors: BTreeSet::from(["pr_status".to_owned(), "custom_cmd".to_owned()]),
        ..DataDemand::default()
    });
    assert!(demand.memory);
    assert!(demand.subagents_tracker);
    assert_eq!(
        demand.custom_collectors,
        BTreeSet::from(["custom_cmd".to_owned(), "pr_status".to_owned()])
    );
}

#[test]
fn vcs_eligibility_gating_covers_explicit_non_git_and_omitted_vcs_fallback() {
    let repo_dir = unique_temp_dir("git-dir");
    let nested_dir = repo_dir.join("sub/deep");
    fs::create_dir_all(repo_dir.join(".git")).unwrap();
    fs::create_dir_all(&nested_dir).unwrap();

    // Explicit "jj" or "hg" suppresses Git even inside a .git directory.
    for vcs_name in ["jj", "hg"] {
        let payload = StdinPayload {
            cwd: Some(repo_dir.to_string_lossy().into_owned()),
            vcs: Some(VcsPayload {
                vcs_type: Some(vcs_name.to_owned()),
                ..VcsPayload::default()
            }),
            ..StdinPayload::default()
        };
        let eligibility = check_git_eligibility(&payload);
        assert_eq!(
            eligibility,
            GitEligibility::ExplicitNonGit(vcs_name.to_owned())
        );
        assert!(!eligibility.is_git());
    }

    // Omitted vcs detects ancestor .git directory.
    let omitted_dir_payload = StdinPayload {
        cwd: Some(nested_dir.to_string_lossy().into_owned()),
        ..StdinPayload::default()
    };
    let dir_eligibility = check_git_eligibility(&omitted_dir_payload);
    assert_eq!(
        dir_eligibility,
        GitEligibility::DetectedGitRoot(repo_dir.clone())
    );
    assert!(dir_eligibility.is_git());

    // Omitted vcs detects linked worktree .git file.
    let worktree_dir = unique_temp_dir("worktree-file");
    let worktree_nested = worktree_dir.join("pkg");
    fs::create_dir_all(&worktree_nested).unwrap();
    fs::write(
        worktree_dir.join(".git"),
        "gitdir: /tmp/main/.git/worktrees/a\n",
    )
    .unwrap();

    let omitted_wt_payload = StdinPayload {
        cwd: Some(worktree_nested.to_string_lossy().into_owned()),
        ..StdinPayload::default()
    };
    let wt_eligibility = check_git_eligibility(&omitted_wt_payload);
    assert_eq!(
        wt_eligibility,
        GitEligibility::DetectedGitRoot(worktree_dir.clone())
    );
    assert!(wt_eligibility.is_git());

    // Omitted vcs outside any Git repo resolves NotGit.
    let plain_dir = unique_temp_dir("no-git");
    fs::create_dir_all(&plain_dir).unwrap();
    let omitted_plain_payload = StdinPayload {
        cwd: Some(plain_dir.to_string_lossy().into_owned()),
        ..StdinPayload::default()
    };
    let plain_eligibility = check_git_eligibility(&omitted_plain_payload);
    assert_eq!(plain_eligibility, GitEligibility::NotGit);
    assert!(!plain_eligibility.is_git());

    let _ = fs::remove_dir_all(&repo_dir);
    let _ = fs::remove_dir_all(&worktree_dir);
    let _ = fs::remove_dir_all(&plain_dir);
}

#[test]
fn decodes_live_antigravity_payload_with_sandbox_object_and_vim_mode() {
    let raw = br#"{
        "cwd": "/tmp/project",
        "session_id": "",
        "conversation_id": "",
        "transcript_path": "/tmp/transcript.jsonl",
        "model": {
            "id": "Gemini 4 Hydrogen (Low)",
            "display_name": "Gemini 4 Hydrogen (Low)",
            "effort": "low"
        },
        "workspace": {
            "current_dir": "/tmp/project",
            "project_dir": "/tmp/project"
        },
        "version": "1.5.30",
        "context_window": {
            "total_input_tokens": 0,
            "total_output_tokens": 0,
            "context_window_size": 1048576,
            "used_percentage": 0,
            "remaining_percentage": 100,
            "current_usage": null
        },
        "exceeds_200k_tokens": null,
        "product": "antigravity",
        "quota": {
            "gemini-5h": {
                "remaining_fraction": 0.7942697,
                "reset_time": "2026-12-12T20:40:00Z",
                "reset_in_seconds": 1397
            }
        },
        "agent_state": "idle",
        "vcs": {"type": "git"},
        "cycle_mode": "auto",
        "sandbox": {"enabled": false},
        "plan_tier": "Google AI Ultra",
        "email": "dev@example.com",
        "terminal_width": 96,
        "vim": {"mode": "NORMAL"}
    }"#;

    let res = decode_stdin_payload(raw);
    assert_eq!(res.status, PayloadDecodeStatus::Valid);
    assert_eq!(res.payload.version.as_deref(), Some("1.5.30"));
    assert_eq!(
        res.payload
            .model
            .as_ref()
            .and_then(|m| m.display_name.as_deref()),
        Some("Gemini 4 Hydrogen (Low)")
    );
    assert_eq!(
        res.payload.sandbox.as_ref().and_then(|sb| sb.as_str()),
        Some("off")
    );
    assert_eq!(
        res.payload.sandbox.as_ref().and_then(|sb| sb.is_enabled()),
        Some(false)
    );
    assert_eq!(
        res.payload.vim.as_ref().and_then(|v| v.mode.as_deref()),
        Some("NORMAL")
    );
    assert_eq!(res.payload.vim.as_ref().and_then(|v| v.enabled), None);
}

#[test]
fn subagents_tracker_contract_handles_mid_batch_spawns_idless_and_idempotence() {
    let sub = |id: Option<&str>, state: Option<&str>| SubagentPayload {
        id: id.map(str::to_owned),
        role: None,
        state: state.map(str::to_owned),
        ..SubagentPayload::default()
    };

    assert!(is_subagent_active(&sub(Some("a"), Some("WORKING"))));
    assert!(!is_subagent_active(&sub(Some("b"), Some("finished"))));

    // Mid-batch spawn raises high-water total from 2 -> 3, then folds at 0 active.
    let (s1, snap1) = advance_subagents_tracker(
        None,
        &[
            sub(Some("sub-1"), Some("WORKING")),
            sub(Some("sub-2"), Some("WORKING")),
        ],
    );
    assert_eq!(
        snap1,
        SubagentsTrackerSnapshot {
            active: 2,
            total: 2,
            stale: 0
        }
    );

    let (s2, snap2) = advance_subagents_tracker(
        Some(s1),
        &[
            sub(Some("sub-1"), Some("WORKING")),
            sub(Some("sub-3"), Some("TOOL_USE")),
        ],
    );
    assert_eq!(
        snap2,
        SubagentsTrackerSnapshot {
            active: 2,
            total: 3,
            stale: 0
        }
    );

    let (s3, snap3) = advance_subagents_tracker(Some(s2), &[]);
    assert_eq!(
        snap3,
        SubagentsTrackerSnapshot {
            active: 0,
            total: 0,
            stale: 3
        }
    );

    // Repeated zero-active ticks with lingering DONE/IDLE remain strictly idempotent.
    let (s4, snap4) = advance_subagents_tracker(
        Some(s3),
        &[
            sub(Some("sub-1"), Some("DONE")),
            sub(Some("sub-2"), Some("IDLE")),
        ],
    );
    assert_eq!(
        snap4,
        SubagentsTrackerSnapshot {
            active: 0,
            total: 0,
            stale: 3
        }
    );

    // ID-less high-water fallback when active > 0.
    let (s5, snap5) = advance_subagents_tracker(
        Some(s4),
        &[sub(None, Some("WORKING")), sub(None, Some("WORKING"))],
    );
    assert_eq!(
        snap5,
        SubagentsTrackerSnapshot {
            active: 2,
            total: 2,
            stale: 3
        }
    );

    let (_, snap6) = advance_subagents_tracker(Some(s5), &[sub(None, Some("DONE"))]);
    assert_eq!(
        snap6,
        SubagentsTrackerSnapshot {
            active: 0,
            total: 0,
            stale: 5
        }
    );
}
