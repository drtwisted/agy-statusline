mod harness;

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ratatui::widgets::{Block, Paragraph};
use serde_json::Value;

fn snapshot_path(fixture_name: &str, mode_suffix: &str) -> PathBuf {
    let stem = fixture_name.strip_suffix(".json").unwrap_or(fixture_name);
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots/replay_smoke")
        .join(format!("{stem}.{mode_suffix}.snap"))
}

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock must be after UNIX_EPOCH")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "agy-statusline-{label}-{}-{nanos}",
        std::process::id()
    ))
}

#[test]
fn canonical_payload_corpus_is_complete_and_valid_json() {
    let names = harness::all_payload_fixture_names();
    assert_eq!(names.len(), 12);

    let mut parsed_by_name = std::collections::BTreeMap::new();
    for name in names {
        let bytes = harness::read_payload_fixture(name);
        let value: Value = serde_json::from_slice(&bytes)
            .unwrap_or_else(|err| panic!("fixture {name} must be valid JSON: {err}"));
        assert!(
            value.is_object(),
            "fixture {name} root JSON value must be an object"
        );
        parsed_by_name.insert(*name, value);
    }

    assert_eq!(parsed_by_name["idle.json"]["agent_state"], "IDLE");
    assert_eq!(parsed_by_name["working.json"]["agent_state"], "WORKING");
    assert_eq!(parsed_by_name["tool_use.json"]["agent_state"], "TOOL_USE");
    assert_eq!(
        parsed_by_name["tool_use.json"]["agent"]["current_tool"],
        "run_command"
    );
    assert_eq!(
        parsed_by_name["tool_confirmation_pending.json"]["tool_confirmation_pending"],
        Value::Bool(true)
    );
    assert_eq!(parsed_by_name["error.json"]["agent_state"], "ERROR");
    assert_eq!(
        parsed_by_name["error.json"]["exceeds_200k_tokens"],
        Value::Bool(true)
    );
    assert_eq!(
        parsed_by_name["narrow_terminal_40.json"]["terminal_width"],
        40
    );
    assert_eq!(
        parsed_by_name["wide_terminal_160.json"]["terminal_width"],
        160
    );
    assert!(
        parsed_by_name["minimal_omitted_fields.json"]
            .get("terminal_width")
            .is_none()
    );
    assert!(
        parsed_by_name["minimal_omitted_fields.json"]
            .get("quota")
            .is_none()
    );
    assert_eq!(parsed_by_name["non_git_vcs_jj.json"]["vcs"]["type"], "jj");
    assert_eq!(parsed_by_name["non_git_vcs_hg.json"]["vcs"]["type"], "hg");
    assert!(
        parsed_by_name["quota_buckets_and_cost.json"]["quota"]
            .as_object()
            .is_some_and(|buckets| buckets.len() >= 2)
    );
    assert!(
        parsed_by_name["quota_buckets_and_cost.json"]["cost"]["total_usd"]
            .as_f64()
            .is_some()
    );
    let agy_live = &parsed_by_name["antigravity_live_quota.json"];
    assert_eq!(agy_live["product"], "antigravity");
    assert_eq!(agy_live["plan_tier"], "Google AI Ultra");
    assert_eq!(agy_live["model"]["id"], "Gemini 4 Hydrogen (Low)");
    assert_eq!(agy_live["terminal_width"], 96);
    assert_eq!(
        agy_live["quota"].as_object().map(serde_json::Map::len),
        Some(4)
    );
    assert!(agy_live["quota"]["3p-5h"].is_object());
    assert!(agy_live["quota"]["3p-weekly"].is_object());
    assert!(agy_live["quota"]["gemini-5h"].is_object());
    assert!(agy_live["quota"]["gemini-weekly"].is_object());

    // Forward-compatible unknown top-level and nested fields.
    assert_eq!(
        parsed_by_name["non_git_vcs_jj.json"]["future_flag"],
        Value::Bool(true)
    );
    assert_eq!(
        parsed_by_name["non_git_vcs_jj.json"]["vcs"]["future_revision_id"],
        "rlvkpnrzqnoowmst"
    );
    assert_eq!(
        parsed_by_name["non_git_vcs_hg.json"]["model"]["future_capability"],
        "adaptive-thinking"
    );
    assert_eq!(
        parsed_by_name["quota_buckets_and_cost.json"]["future_billing_cycle"],
        "2026-12"
    );
    assert_eq!(
        parsed_by_name["quota_buckets_and_cost.json"]["quota"]["claude-opus-4-1"]["future_burst_limit"],
        50
    );
}

#[test]
fn canonical_transcript_corpus_covers_valid_empty_and_malformed_line1() {
    let names = harness::all_transcript_fixture_names();
    assert_eq!(names.len(), 3);

    let valid = harness::read_transcript_fixture("valid_line1.jsonl");
    let first_line = valid
        .lines()
        .next()
        .expect("valid_line1.jsonl must contain line 1");
    let record: Value =
        serde_json::from_str(first_line).expect("valid_line1.jsonl line 1 must be valid JSON");
    assert_eq!(record["step_index"], 0);
    assert!(
        record["created_at"]
            .as_str()
            .is_some_and(|ts| ts.contains('T') && ts.ends_with('Z')),
        "created_at must be an ISO-8601 UTC timestamp"
    );

    let empty = harness::read_transcript_fixture("empty.jsonl");
    assert!(empty.is_empty(), "empty.jsonl must have zero bytes");

    let malformed = harness::read_transcript_fixture("malformed_line1.jsonl");
    let malformed_first_line = malformed
        .lines()
        .next()
        .expect("malformed_line1.jsonl must contain line 1");
    assert!(
        serde_json::from_str::<Value>(malformed_first_line).is_err(),
        "malformed_line1.jsonl line 1 must fail JSON parsing"
    );
}

#[test]
fn replay_all_payloads_in_status_line_and_title_modes() {
    for name in harness::all_payload_fixture_names() {
        let bytes = harness::read_payload_fixture(name);
        let parsed: Value = serde_json::from_slice(&bytes).expect("fixture must parse as JSON");

        // statusLine mode (no mode flags)
        let status_res = harness::run_piped_isolated(&[], &bytes);
        assert_eq!(
            status_res.exit_code,
            Some(0),
            "statusLine exit code failed for {name}"
        );
        assert!(
            status_res.stderr.is_empty(),
            "statusLine stderr must be empty for {name}: {:?}",
            status_res.stderr
        );
        assert!(
            !status_res.stdout.is_empty(),
            "statusLine stdout must render live output for {name}"
        );
        assert!(
            status_res.duration < Duration::from_secs(5),
            "statusLine run exceeded 5s hard timeout for {name}: {:?}",
            status_res.duration
        );
        harness::assert_no_terminal_control_sequences(&status_res.stdout)
            .unwrap_or_else(|err| panic!("terminal-control check failed for {name}: {err}"));
        if let Some(width) = parsed
            .get("terminal_width")
            .and_then(Value::as_u64)
            .and_then(|w| usize::try_from(w).ok())
        {
            harness::assert_lines_fit_width(&status_res.stdout, width)
                .unwrap_or_else(|err| panic!("width check failed for {name}: {err}"));
        }
        harness::assert_golden(snapshot_path(name, "status_line"), &status_res.stdout);

        // --title mode
        let title_res = harness::run_piped_isolated(&["--title"], &bytes);
        assert_eq!(
            title_res.exit_code,
            Some(0),
            "--title exit code failed for {name}"
        );
        assert!(
            title_res.stderr.is_empty(),
            "--title stderr must be empty for {name}: {:?}",
            title_res.stderr
        );
        assert!(
            !title_res.stdout.is_empty(),
            "--title stdout must render live output for {name}"
        );
        assert!(
            title_res.duration < Duration::from_secs(5),
            "--title run exceeded 5s hard timeout for {name}: {:?}",
            title_res.duration
        );
        harness::assert_no_terminal_control_sequences(&title_res.stdout).unwrap_or_else(|err| {
            panic!("--title terminal-control check failed for {name}: {err}")
        });
        harness::assert_plain_text_title(&title_res.stdout)
            .unwrap_or_else(|err| panic!("title purity check failed for {name}: {err}"));
        harness::assert_golden(snapshot_path(name, "title"), &title_res.stdout);
    }
}

#[test]
fn harness_strips_ansi_and_measures_unicode_display_width() {
    let styled_csi = "\x1b[38;2;255;128;0mHello\x1b[0m \x1b[1;32mWorld\x1b[K\x1b[0m";
    assert_eq!(harness::strip_ansi(styled_csi), "Hello World");
    assert_eq!(harness::display_width(styled_csi), 11);

    let osc8_bel = "\x1b]8;;https://example.com\x07Docs\x1b]8;;\x07";
    assert_eq!(harness::strip_ansi(osc8_bel), "Docs");
    assert_eq!(harness::display_width(osc8_bel), 4);

    let osc8_st = "\x1b]8;;https://example.com\x1b\\Repo\x1b]8;;\x1b\\";
    assert_eq!(harness::strip_ansi(osc8_st), "Repo");
    assert_eq!(harness::display_width(osc8_st), 4);

    let misc_esc = "\x1b(B\x1bMPlain\x1b_app-payload\x1b\\Text\x1b[";
    assert_eq!(harness::strip_ansi(misc_esc), "PlainText");

    assert_eq!(harness::display_width("日本語"), 6);
    assert_eq!(harness::display_width("🦀"), 2);
    assert_eq!(harness::display_width("e\u{0301}"), 1);

    let fit = "\x1b[36m日本語\x1b[0m 🦀";
    assert!(harness::assert_lines_fit_width(fit, 9).is_ok());
    let overflow = harness::assert_lines_fit_width(fit, 8);
    assert!(overflow.is_err());
}

#[test]
fn harness_validates_plain_text_titles() {
    assert!(harness::assert_plain_text_title("").is_ok());
    assert!(harness::assert_plain_text_title("agy-statusline | main").is_ok());
    assert!(harness::assert_plain_text_title("agy-statusline | main\n").is_ok());
    assert!(harness::assert_plain_text_title("agy-statusline | main\r\n").is_ok());

    assert!(harness::assert_plain_text_title("line1\nline2").is_err());
    assert!(harness::assert_plain_text_title("line1\rline2").is_err());
    assert!(harness::assert_plain_text_title("\x1b[31mred\x1b[0m").is_err());
    assert!(harness::assert_plain_text_title("\x1b]0;window\x07").is_err());
    assert!(harness::assert_plain_text_title("bell\x07title").is_err());
}

#[test]
fn harness_golden_snapshot_match_mismatch_and_refresh() {
    let temp_dir = unique_temp_dir("golden");
    let snap = temp_dir.join("nested/example.snap");

    // Missing snapshot fails cleanly with UPDATE_SNAPSHOTS=1 guidance.
    let missing_err = harness::check_golden_with_update(&snap, "line1\n", false)
        .expect_err("missing snapshot must fail");
    assert!(missing_err.contains("UPDATE_SNAPSHOTS=1"));

    // Update mode creates parent directories and writes normalized snapshot.
    harness::assert_golden_with_update(&snap, "line1\r\nline2\r\n", true);
    assert_eq!(
        fs::read_to_string(&snap).expect("written snapshot must be readable"),
        "line1\nline2\n"
    );

    // Default verification succeeds on matching output (even with CRLF normalization).
    harness::assert_golden_with_update(&snap, "line1\r\nline2\n", false);

    // Mismatched output fails with diff details.
    let mismatch_err = harness::check_golden_with_update(&snap, "line1\nchanged\n", false)
        .expect_err("mismatched snapshot must fail");
    assert!(mismatch_err.contains("golden snapshot mismatch"));
    assert!(mismatch_err.contains("UPDATE_SNAPSHOTS=1"));

    // Refreshing overwrites with new expected content.
    harness::assert_golden_with_update(&snap, "line1\nchanged\n", true);
    harness::assert_golden_with_update(&snap, "line1\nchanged\n", false);

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn harness_renders_and_inspects_headless_test_backend() {
    let mut terminal = harness::create_test_terminal(24, 4);

    terminal
        .draw(|frame| {
            let widget = Paragraph::new("agy-statusline\nstatus: IDLE")
                .block(Block::bordered().title("Workbench"));
            frame.render_widget(widget, frame.area());
        })
        .expect("headless draw must succeed");

    let buffer = terminal.backend().buffer();
    let lines = harness::buffer_lines(buffer);
    assert_eq!(lines.len(), 4);
    assert!(lines[0].contains("Workbench"));
    assert!(lines[1].contains("agy-statusline"));
    assert!(lines[2].contains("status: IDLE"));

    let full_text = harness::buffer_text(buffer);
    assert!(full_text.contains("Workbench"));
    assert!(full_text.contains("status: IDLE"));
}

#[test]
fn harness_rejects_terminal_control_sequences_while_allowing_sgr_and_osc8() {
    let valid_sgr_and_osc8 = "\x1b[1;38;2;255;128;0m* WORKING\x1b[0m \x1b]8;;https://example.com\x1b\\repo\x1b]8;;\x1b\\\n";
    assert!(harness::assert_no_terminal_control_sequences(valid_sgr_and_osc8).is_ok());

    let forbidden = [
        "\x1b[?1049h",
        "\x1b[?1049l",
        "\x1b[?1000h",
        "\x1b[?1006h",
        "\x1b[?1015h",
        "\x1b[6n",
        "\x1b[c",
        "\x1b[>c",
        "\x1b]10;?\x07",
        "\x1b]11;?\x1b\\",
    ];
    for seq in forbidden {
        assert!(
            harness::assert_no_terminal_control_sequences(seq).is_err(),
            "expected forbidden sequence {seq:?} to be rejected"
        );
    }
}
