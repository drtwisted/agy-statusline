mod harness;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use agy_statusline::config::{ThemeKind, builtin_presets};
use serde_json::{Value, json};

static E2E_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_agy-statusline")
}

struct E2eSandbox {
    root: PathBuf,
}

impl E2eSandbox {
    fn new(label: &str) -> Self {
        let seq = E2E_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "agy-statusline-e2e-{label}-{}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&root).expect("create e2e sandbox");
        Self { root }
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    fn base_cmd(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(bin_path());
        cmd.args(args)
            .env_remove("AGY_STATUSLINE_CONFIG")
            .env_remove("AGY_SETTINGS_PATH")
            .env_remove("AGY_STATUSLINE_CACHE_DIR")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("XDG_CACHE_HOME")
            .env_remove("APPDATA")
            .env_remove("LOCALAPPDATA")
            .env_remove("NO_COLOR")
            .env_remove("COLUMNS")
            .env("AGY_STATUSLINE_NERD_FONT", "0")
            .env("HOME", &self.root)
            .env("USERPROFILE", &self.root)
            .env("COLORTERM", "truecolor")
            .env("TERM", "xterm-256color")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    }

    fn run_null_stdin(&self, args: &[&str]) -> Output {
        self.base_cmd(args)
            .output()
            .expect("execute agy-statusline with null stdin")
    }

    fn run_with_stdin(&self, args: &[&str], input: &[u8]) -> Output {
        let mut child = self
            .base_cmd(args)
            .stdin(Stdio::piped())
            .spawn()
            .expect("spawn agy-statusline with piped stdin");
        child
            .stdin
            .as_mut()
            .expect("stdin pipe")
            .write_all(input)
            .expect("write stdin bytes");
        child.wait_with_output().expect("wait for agy-statusline")
    }
}

impl Drop for E2eSandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).expect("read json file")).expect("parse json file")
}

#[test]
fn piped_status_line_and_title_with_custom_config_and_degraded_recovery() {
    let sandbox = E2eSandbox::new("piped_modes");
    let cfg_path = sandbox.path("cfg/settings.json");
    let cfg_str = cfg_path.to_str().unwrap();
    fs::create_dir_all(cfg_path.parent().unwrap()).unwrap();
    fs::write(
        &cfg_path,
        serde_json::to_vec_pretty(&json!({
            "schemaVersion": 1,
            "lines": [
                {
                    "widgets": [
                        { "type": "custom_text", "fg": "cyan", "options": { "text": "E2E" } },
                        { "type": "agent_state" },
                        { "type": "context_window" }
                    ]
                }
            ],
            "title": {
                "widgets": [
                    { "type": "custom_text", "options": { "text": "E2E_TITLE" } },
                    { "type": "agent_state" }
                ],
                "separator": " :: "
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let payload = harness::read_payload_fixture("working.json");

    let status = sandbox.run_with_stdin(&["--config", cfg_str], &payload);
    assert_eq!(status.status.code(), Some(0));
    assert!(status.stderr.is_empty());
    let status_out = String::from_utf8(status.stdout).unwrap();
    harness::assert_no_terminal_control_sequences(&status_out).unwrap();
    harness::assert_lines_fit_width(&status_out, 120).unwrap();
    let status_plain = harness::strip_ansi(&status_out);
    assert!(status_plain.contains("E2E"));
    assert!(status_plain.contains("WORKING"));
    assert!(!status_plain.contains("[!CFG]"));

    let title = sandbox.run_with_stdin(&["--config", cfg_str, "--title"], &payload);
    assert_eq!(title.status.code(), Some(0));
    assert!(title.stderr.is_empty());
    let title_out = String::from_utf8(title.stdout).unwrap();
    harness::assert_plain_text_title(&title_out).unwrap();
    assert_eq!(title_out, "E2E_TITLE :: > WORKING\n");

    // Corrupt config triggers [!CFG] on line 1 of statusLine, omits it from --title, and leaves disk intact.
    let corrupt_bytes = b"{corrupt json";
    fs::write(&cfg_path, corrupt_bytes).unwrap();

    let degraded_status = sandbox.run_with_stdin(&["--config", cfg_str], &payload);
    assert_eq!(degraded_status.status.code(), Some(0));
    assert!(degraded_status.stderr.is_empty());
    let degraded_str = String::from_utf8(degraded_status.stdout).unwrap();
    harness::assert_no_terminal_control_sequences(&degraded_str).unwrap();
    let line1 = harness::strip_ansi(degraded_str.lines().next().unwrap_or(""));
    assert!(line1.contains("[!CFG]"), "line 1 missing [!CFG]: {line1:?}");

    let degraded_title = sandbox.run_with_stdin(&["--config", cfg_str, "--title"], &payload);
    assert_eq!(degraded_title.status.code(), Some(0));
    assert!(degraded_title.stderr.is_empty());
    let degraded_title_str = String::from_utf8(degraded_title.stdout).unwrap();
    harness::assert_plain_text_title(&degraded_title_str).unwrap();
    assert!(!degraded_title_str.contains("[!CFG]"));
    assert_eq!(fs::read(&cfg_path).unwrap(), corrupt_bytes);
}

#[test]
fn preview_subcommand_e2e_scenarios_payload_stdin_presets_width_plain_and_errors() {
    let sandbox = E2eSandbox::new("preview");
    let legacy_cfg = sandbox.path("cfg/legacy.json");
    let legacy_str = legacy_cfg.to_str().unwrap();
    let legacy_bytes = br#"{"lines":[[{"type":"agent_state"},{"type":"cwd"}]]}"#;
    fs::create_dir_all(legacy_cfg.parent().unwrap()).unwrap();
    fs::write(&legacy_cfg, legacy_bytes).unwrap();

    // 1. Scenario + preset + width + plain leaves disk and cache untouched.
    let preset_out = sandbox.run_null_stdin(&[
        "--config",
        legacy_str,
        "preview",
        "--scenario",
        "high_context",
        "--preset",
        "compact",
        "--width",
        "80",
        "--plain",
    ]);
    assert_eq!(preset_out.status.code(), Some(0));
    assert!(preset_out.stderr.is_empty());
    let preset_str = String::from_utf8(preset_out.stdout).unwrap();
    assert!(!preset_str.contains('\x1b'));
    harness::assert_lines_fit_width(&preset_str, 80).unwrap();
    assert!(preset_str.contains("WORKING"));
    assert_eq!(fs::read(&legacy_cfg).unwrap(), legacy_bytes);
    assert!(!sandbox.path(".cache").exists());

    // 2. --payload + --title
    let working_fixture = harness::payload_fixture_path("working.json");
    let payload_title = sandbox.run_null_stdin(&[
        "--config",
        legacy_str,
        "preview",
        "--payload",
        working_fixture.to_str().unwrap(),
        "--title",
    ]);
    assert_eq!(payload_title.status.code(), Some(0));
    assert!(payload_title.stderr.is_empty());
    let payload_title_str = String::from_utf8(payload_title.stdout).unwrap();
    harness::assert_plain_text_title(&payload_title_str).unwrap();
    assert!(payload_title_str.contains("WORKING"));
    assert!(!sandbox.path(".cache").exists());

    // 3. --stdin statusLine
    let working_bytes = harness::read_payload_fixture("working.json");
    let stdin_preview = sandbox.run_with_stdin(
        &["--config", legacy_str, "preview", "--stdin"],
        &working_bytes,
    );
    assert_eq!(stdin_preview.status.code(), Some(0));
    assert!(stdin_preview.stderr.is_empty());
    let stdin_preview_str = String::from_utf8(stdin_preview.stdout).unwrap();
    harness::assert_no_terminal_control_sequences(&stdin_preview_str).unwrap();
    assert!(harness::strip_ansi(&stdin_preview_str).contains("WORKING"));
    assert_eq!(fs::read(&legacy_cfg).unwrap(), legacy_bytes);
    assert!(!sandbox.path(".cache").exists());

    // 4. Error handling: unknown scenario/preset/missing file -> exit 1; conflicting flags -> exit 2.
    let bad_scenario = sandbox.run_null_stdin(&["preview", "--scenario", "unknown_mode"]);
    assert_eq!(bad_scenario.status.code(), Some(1));
    assert!(
        String::from_utf8(bad_scenario.stderr)
            .unwrap()
            .contains("unknown scenario")
    );

    let bad_preset = sandbox.run_null_stdin(&["preview", "--preset", "does-not-exist"]);
    assert_eq!(bad_preset.status.code(), Some(1));
    let bad_preset_err = String::from_utf8(bad_preset.stderr).unwrap();
    assert!(bad_preset_err.contains("unknown preset"));
    assert!(bad_preset_err.contains("compact"));

    let missing_payload = sandbox.run_null_stdin(&[
        "preview",
        "--payload",
        sandbox.path("nope.json").to_str().unwrap(),
    ]);
    assert_eq!(missing_payload.status.code(), Some(1));
    assert!(!missing_payload.stderr.is_empty());

    let conflict = sandbox.run_null_stdin(&[
        "preview",
        "--scenario",
        "idle",
        "--payload",
        working_fixture.to_str().unwrap(),
    ]);
    assert_eq!(conflict.status.code(), Some(2));
    assert!(conflict.stdout.is_empty());
    assert!(!conflict.stderr.is_empty());
}

#[test]
fn doctor_human_and_json_cover_host_config_environment_and_timing_read_only() {
    let sandbox = E2eSandbox::new("doctor");
    let agy_settings = sandbox.path("agy/settings.json");
    let cfg_path = sandbox.path("cfg/settings.json");
    let agy_str = agy_settings.to_str().unwrap();
    let cfg_str = cfg_path.to_str().unwrap();
    fs::create_dir_all(agy_settings.parent().unwrap()).unwrap();
    fs::create_dir_all(cfg_path.parent().unwrap()).unwrap();

    // Case 1: Boolean statusLine + broken command path -> exit 1 with circuit breaker hint, disk untouched.
    let broken_host = serde_json::to_vec_pretty(&json!({
        "statusLine": true,
        "title": {
            "type": "command",
            "command": sandbox.path("missing/agy-statusline --title").to_string_lossy(),
            "enabled": true
        }
    }))
    .unwrap();
    fs::write(&agy_settings, &broken_host).unwrap();
    fs::write(&cfg_path, br#"{"schemaVersion":1,"lines":[]}"#).unwrap();

    let broken_out =
        sandbox.run_null_stdin(&["--config", cfg_str, "doctor", "--agy-settings", agy_str]);
    assert_eq!(broken_out.status.code(), Some(1));
    assert!(broken_out.stderr.is_empty());
    let broken_human = String::from_utf8(broken_out.stdout).unwrap();
    assert!(broken_human.contains("[Host — Antigravity CLI]"));
    assert!(broken_human.contains("[Config — agy-statusline]"));
    assert!(broken_human.contains("[Environment & Tools]"));
    assert!(broken_human.contains("[Render Timing]"));
    assert!(broken_human.contains("[ERR]"));
    assert!(broken_human.contains("boolean `true`"));
    assert!(broken_human.contains("30 consecutive failures"));
    assert!(broken_human.contains("was not found on disk"));
    assert_eq!(fs::read(&agy_settings).unwrap(), broken_host);

    // Case 2: Valid absolute statusLine + disabled title + legacy v0 config -> Warn -> exit 0, disk untouched.
    let legacy_bytes = br#"{"lines":[[{"type":"agent_state"}]]}"#;
    fs::write(&cfg_path, legacy_bytes).unwrap();
    fs::write(
        &agy_settings,
        serde_json::to_vec_pretty(&json!({
            "statusLine": {
                "type": "command",
                "command": format!("\"{}\"", bin_path()),
                "enabled": true
            },
            "title": {
                "type": "command",
                "command": format!("\"{}\" --title", bin_path()),
                "enabled": false
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let warn_out = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "doctor",
        "--json",
        "--agy-settings",
        agy_str,
    ]);
    assert_eq!(warn_out.status.code(), Some(0));
    assert!(warn_out.stderr.is_empty());
    let warn_json: Value = serde_json::from_slice(&warn_out.stdout).unwrap();
    assert_eq!(warn_json["overall_severity"], json!("warn"));
    assert!(warn_json["timing_ms"].as_f64().is_some());
    let section_ids: Vec<&str> = warn_json["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        section_ids,
        vec!["host", "config", "environment", "render_timing"]
    );
    let diags = warn_json["diagnostics"].as_array().unwrap();
    assert!(
        diags
            .iter()
            .any(|d| d["code"] == json!("hook.disabled") && d["hook"] == json!("title"))
    );
    assert!(
        diags
            .iter()
            .any(|d| d["code"] == json!("config.legacy_schema"))
    );
    assert_eq!(fs::read(&cfg_path).unwrap(), legacy_bytes);
    assert!(!sandbox.path(".cache").exists());

    // Case 3: Corrupt config -> exit 1 with Safe Config Recovery guidance, corrupt file untouched.
    let corrupt_bytes = b"{broken config";
    fs::write(&cfg_path, corrupt_bytes).unwrap();
    let corrupt_out = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "doctor",
        "--json",
        "--agy-settings",
        agy_str,
    ]);
    assert_eq!(corrupt_out.status.code(), Some(1));
    let corrupt_json: Value = serde_json::from_slice(&corrupt_out.stdout).unwrap();
    assert_eq!(corrupt_json["overall_severity"], json!("error"));
    assert!(
        corrupt_json["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["code"] == json!("config.degraded"))
    );
    assert_eq!(fs::read(&cfg_path).unwrap(), corrupt_bytes);
}

#[test]
fn full_cli_lifecycle_install_doctor_export_import_preview_uninstall() {
    let sandbox = E2eSandbox::new("lifecycle");
    let agy_settings = sandbox.path("agy/settings.json");
    let cfg_path = sandbox.path("cfg/settings.json");
    let export_path = sandbox.path("exports/portable.json");
    let agy_str = agy_settings.to_str().unwrap();
    let cfg_str = cfg_path.to_str().unwrap();

    fs::create_dir_all(agy_settings.parent().unwrap()).unwrap();
    let external_hook = json!({
        "type": "command",
        "command": "node /tmp/other-status.js",
        "enabled": true
    });
    fs::write(
        &agy_settings,
        serde_json::to_vec_pretty(&json!({
            "theme": "gruvbox",
            "statusLine": external_hook.clone()
        }))
        .unwrap(),
    )
    .unwrap();

    // 1. Install --all --force with absolute executable path + --forward-config.
    let install = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "install",
        "--all",
        "--force",
        "--command-strategy",
        "absolute",
        "--forward-config",
        "--agy-settings",
        agy_str,
    ]);
    assert_eq!(install.status.code(), Some(0));

    // 2. Doctor exits 0 with healthy host hooks.
    let doctor = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "doctor",
        "--json",
        "--agy-settings",
        agy_str,
    ]);
    assert_eq!(doctor.status.code(), Some(0));
    let doctor_json: Value = serde_json::from_slice(&doctor.stdout).unwrap();
    assert_ne!(doctor_json["overall_severity"], json!("error"));

    // 3. Export -> Import --merge -> Preview
    let export = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "export",
        "--output",
        export_path.to_str().unwrap(),
    ]);
    assert_eq!(export.status.code(), Some(0));
    assert!(export_path.exists());

    let import_merge = sandbox.run_with_stdin(
        &["--config", cfg_str, "import", "-", "--merge"],
        br#"{"globals":{"minimalist":true}}"#,
    );
    assert_eq!(import_merge.status.code(), Some(0));
    assert_eq!(read_json(&cfg_path)["globals"]["minimalist"], json!(true));

    let preview = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "preview",
        "--scenario",
        "working",
        "--preset",
        "detailed",
        "--plain",
    ]);
    assert_eq!(preview.status.code(), Some(0));
    let preview_str = String::from_utf8(preview.stdout).unwrap();
    assert!(!preview_str.contains('\x1b'));
    assert!(preview_str.contains("WORKING"));

    // 4. Uninstall --all --restore-previous recovers external statusLine and removes title.
    let uninstall_title = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "uninstall",
        "--title",
        "--agy-settings",
        agy_str,
    ]);
    assert_eq!(uninstall_title.status.code(), Some(0));

    let restore_sl = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "uninstall",
        "--status-line",
        "--restore-previous",
        "--agy-settings",
        agy_str,
    ]);
    assert_eq!(restore_sl.status.code(), Some(0));

    let final_agy = read_json(&agy_settings);
    assert_eq!(final_agy["statusLine"], external_hook);
    assert!(final_agy.get("title").is_none());
    assert_eq!(final_agy["theme"], json!("gruvbox"));
}

#[test]
fn subcommand_error_routing_under_null_stdin_vs_piped_invalid_flags() {
    let sandbox = E2eSandbox::new("routing");

    for args in [
        &["install", "--unknown-flag"][..],
        &["uninstall", "--unknown-flag"][..],
        &["export", "--unknown-flag"][..],
        &["import"][..],
        &["preview", "--unknown-flag"][..],
        &["preview", "--scenario", "idle", "--stdin"][..],
        &["--config", "/tmp/c.json", "doctor", "--unknown-flag"][..],
    ] {
        let out = sandbox.run_null_stdin(args);
        assert_eq!(
            out.status.code(),
            Some(2),
            "expected exit 2 for {args:?}, stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
    }

    let piped_invalid = sandbox.run_null_stdin(&["--unknown-piped-flag"]);
    assert_eq!(piped_invalid.status.code(), Some(0));
    assert!(piped_invalid.stderr.is_empty());
}

#[test]
fn piped_antigravity_live_quota_modes_and_hidden_label() {
    let sandbox = E2eSandbox::new("agy_live_quota");
    let cfg_path = sandbox.path("cfg/settings.json");
    let cfg_str = cfg_path.to_str().unwrap();
    fs::create_dir_all(cfg_path.parent().unwrap()).unwrap();

    let payload = harness::read_payload_fixture("antigravity_live_quota.json");

    let run_with_quota_widget = |widget_json: Value| -> String {
        fs::write(
            &cfg_path,
            serde_json::to_vec_pretty(&json!({
                "schemaVersion": 1,
                "lines": [{ "widgets": [widget_json] }]
            }))
            .unwrap(),
        )
        .unwrap();

        let out = sandbox.run_with_stdin(&["--config", cfg_str], &payload);
        assert_eq!(out.status.code(), Some(0));
        assert!(out.stderr.is_empty());
        let stdout = String::from_utf8(out.stdout).unwrap();
        harness::assert_no_terminal_control_sequences(&stdout).unwrap();
        harness::assert_lines_fit_width(&stdout, 96).unwrap();
        harness::strip_ansi(&stdout).trim().to_owned()
    };

    // 1. Default (`window: "5h"`): resolves active Gemini 5h bucket.
    assert_eq!(
        run_with_quota_widget(json!({ "type": "quota" })),
        "5h 79.4% (0s)"
    );

    // 2. Weekly (`window: "weekly"`): resolves active Gemini weekly bucket.
    assert_eq!(
        run_with_quota_widget(json!({ "type": "quota", "options": { "window": "weekly" } })),
        "7d 75.7% (12h23m)"
    );

    // 3. Any (`window: "any"`): picks lowest remaining in active Gemini family (gemini-weekly 75.7%).
    assert_eq!(
        run_with_quota_widget(json!({ "type": "quota", "options": { "window": "any" } })),
        "quota 75.7% (12h23m)"
    );

    // 4. All (`selection: "all"`, `window: "any"`, `label: ""`): lists all 4 humanized buckets with no prefix label.
    assert_eq!(
        run_with_quota_widget(json!({
            "type": "quota",
            "label": "",
            "options": {
                "selection": "all",
                "window": "any",
                "max_buckets": 4
            }
        })),
        "3P 5h 100% | 3P 7d 100% | Gemini 5h 79.4% (0s) | Gemini 7d 75.7% (12h23m)"
    );
}

#[test]
fn piped_nerd_font_env_override_controls_auto_icons_and_title_safeguard() {
    let sandbox = E2eSandbox::new("nerd_font_env");
    let cfg_path = sandbox.path("cfg/settings.json");
    let cfg_str = cfg_path.to_str().unwrap();
    fs::create_dir_all(cfg_path.parent().unwrap()).unwrap();

    fs::write(
        &cfg_path,
        serde_json::to_vec_pretty(&json!({
            "schemaVersion": 1,
            "globals": {
                "nerd_font": "auto"
            },
            "lines": [
                {
                    "widgets": [
                        { "type": "agent_state" },
                        { "type": "cwd" },
                        { "type": "quota" }
                    ]
                }
            ],
            "title": {
                "widgets": [
                    { "type": "agent_state" },
                    { "type": "cwd" }
                ]
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let payload = harness::read_payload_fixture("antigravity_live_quota.json");
    let run_with_nf = |args: &[&str], nf_env: &str| -> String {
        let mut child = sandbox
            .base_cmd(args)
            .env("AGY_STATUSLINE_NERD_FONT", nf_env)
            .stdin(Stdio::piped())
            .spawn()
            .expect("spawn agy-statusline");
        child.stdin.as_mut().unwrap().write_all(&payload).unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(0));
        assert!(out.stderr.is_empty());
        String::from_utf8(out.stdout).unwrap()
    };

    // AGY_STATUSLINE_NERD_FONT=1 enables default Nerd Font icons on statusLine, dedups agent_state
    // indicator, and leaves --title free of PUA glyphs.
    let status_on = run_with_nf(&["--config", cfg_str], "1");
    let status_on_plain = harness::strip_ansi(&status_on);
    assert!(status_on_plain.contains("\u{f135} IDLE"));
    assert!(!status_on_plain.contains("* IDLE"));
    assert!(status_on_plain.contains('\u{f07b}'));
    assert!(status_on_plain.contains("\u{f252} 5h 79.4% (0s)"));

    let title_on = run_with_nf(&["--config", cfg_str, "--title"], "1");
    harness::assert_plain_text_title(&title_on).unwrap();
    assert!(
        !title_on
            .chars()
            .any(|c| ('\u{E000}'..='\u{F8FF}').contains(&c))
    );
    assert!(title_on.contains("* IDLE"));

    // AGY_STATUSLINE_NERD_FONT=0 disables automatic Nerd Font icons under nerd_font="auto".
    let status_off = run_with_nf(&["--config", cfg_str], "0");
    let status_off_plain = harness::strip_ansi(&status_off);
    assert!(
        !status_off_plain
            .chars()
            .any(|c| ('\u{E000}'..='\u{F8FF}').contains(&c))
    );
    assert!(status_off_plain.contains("* IDLE"));

    // Explicit options.icon="" suppresses cwd's default Nerd Font icon even when AGY_STATUSLINE_NERD_FONT=1.
    fs::write(
        &cfg_path,
        serde_json::to_vec_pretty(&json!({
            "schemaVersion": 1,
            "globals": {
                "nerd_font": "auto"
            },
            "lines": [
                {
                    "widgets": [
                        { "type": "agent_state" },
                        { "type": "cwd", "options": { "icon": "" } }
                    ]
                }
            ]
        }))
        .unwrap(),
    )
    .unwrap();
    let suppressed = harness::strip_ansi(&run_with_nf(&["--config", cfg_str], "1"));
    assert!(suppressed.contains("\u{f135} IDLE"));
    assert!(!suppressed.contains('\u{f07b}'));
}

#[test]
fn preview_supports_all_31_builtin_presets_with_styled_and_plain_modes() {
    let sandbox = E2eSandbox::new("preview_all_31");
    let presets = builtin_presets();
    assert_eq!(presets.len(), 31);

    for preset in &presets {
        let out = sandbox.run_null_stdin(&[
            "preview",
            "--scenario",
            "working",
            "--preset",
            &preset.id,
            "--width",
            "100",
        ]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "preview failed for preset '{}': stderr={}",
            preset.id,
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            out.stderr.is_empty(),
            "unexpected stderr for preset '{}': {}",
            preset.id,
            String::from_utf8_lossy(&out.stderr)
        );

        let stdout = String::from_utf8(out.stdout).expect("valid utf8 stdout");
        assert!(
            !stdout.trim().is_empty(),
            "empty stdout for preset '{}'",
            preset.id
        );
        harness::assert_no_terminal_control_sequences(&stdout).unwrap();
        harness::assert_lines_fit_width(&stdout, 100).unwrap();

        let plain = harness::strip_ansi(&stdout);
        assert!(
            plain.contains("WORKING"),
            "missing WORKING in preview output for '{}': {plain:?}",
            preset.id
        );

        if matches!(preset.kind, ThemeKind::Color | ThemeKind::Compound) {
            assert!(
                stdout.contains("\x1b["),
                "expected SGR escape sequences under COLORTERM=truecolor for '{}': {stdout:?}",
                preset.id
            );
        }
        if preset.visual_globals.palette.is_some() {
            assert!(
                stdout.contains("38;2;"),
                "expected truecolor 38;2; SGR escape for palette preset '{}': {stdout:?}",
                preset.id
            );
        }
    }

    let representative_ids = [
        "powerline",
        "nerd-font",
        "kanagawa-wave",
        "kanagawa-lotus",
        "catppuccin-latte",
        "gruvbox-light",
        "high-contrast",
        "kanagawa-powerline",
        "tokyo-night-detailed",
        "catppuccin-compact",
        "pilled",
        "catppuccin-pilled",
        "tokyo-night-pilled",
        "kanagawa-pilled",
        "center-pilled",
    ];

    for id in representative_ids {
        let styled = sandbox.run_null_stdin(&[
            "preview",
            "--scenario",
            "working",
            "--preset",
            id,
            "--width",
            "100",
        ]);
        assert_eq!(styled.status.code(), Some(0));
        assert!(styled.stderr.is_empty());
        let styled_str = String::from_utf8(styled.stdout).unwrap();

        let plain = sandbox.run_null_stdin(&[
            "preview",
            "--scenario",
            "working",
            "--preset",
            id,
            "--width",
            "100",
            "--plain",
        ]);
        assert_eq!(plain.status.code(), Some(0));
        assert!(plain.stderr.is_empty());
        let plain_str = String::from_utf8(plain.stdout).unwrap();

        assert!(
            !plain_str.contains('\x1b'),
            "--plain emitted escape sequence for '{id}': {plain_str:?}"
        );
        harness::assert_lines_fit_width(&plain_str, 100).unwrap();
        assert_eq!(plain_str, harness::strip_ansi(&styled_str));

        if id == "nerd-font" {
            assert!(
                plain_str.contains('│') && !plain_str.contains('\u{e0b1}'),
                "expected Nerd Font Off degraded '│' separator for '{id}': {plain_str:?}"
            );
            let nf_on = sandbox
                .base_cmd(&[
                    "preview",
                    "--scenario",
                    "working",
                    "--preset",
                    id,
                    "--width",
                    "100",
                    "--plain",
                ])
                .env("AGY_STATUSLINE_NERD_FONT", "1")
                .output()
                .expect("execute preview with nerd font on");
            assert_eq!(nf_on.status.code(), Some(0));
            let nf_on_str = String::from_utf8(nf_on.stdout).unwrap();
            assert!(
                nf_on_str.contains('\u{e0b1}'),
                "expected powerline separator with AGY_STATUSLINE_NERD_FONT=1 for '{id}': {nf_on_str:?}"
            );
        }
        if matches!(id, "powerline" | "kanagawa-powerline") {
            assert!(
                !plain_str
                    .chars()
                    .any(|c| matches!(c, '\u{e000}'..='\u{f8ff}')),
                "expected Nerd Font Off zero-PUA output for '{id}': {plain_str:?}"
            );
            // Distinct alternating surfaces render as clean adjacent color blocks when NF is off.
            let (bg_a, bg_b) = if id == "powerline" {
                ("48;5;237", "48;5;239")
            } else {
                ("48;2;42;42;55", "48;2;54;54;70")
            };
            assert!(
                styled_str.contains(bg_a) && styled_str.contains(bg_b),
                "expected alternating chained surface backgrounds ({bg_a}, {bg_b}) for '{id}': {styled_str:?}"
            );
            let nf_on = sandbox
                .base_cmd(&[
                    "preview",
                    "--scenario",
                    "working",
                    "--preset",
                    id,
                    "--width",
                    "100",
                    "--plain",
                ])
                .env("AGY_STATUSLINE_NERD_FONT", "1")
                .output()
                .expect("execute preview with nerd font on");
            assert_eq!(nf_on.status.code(), Some(0));
            let nf_on_str = String::from_utf8(nf_on.stdout).unwrap();
            assert!(
                nf_on_str.contains('\u{e0b0}') && !nf_on_str.contains('\u{e0b1}'),
                "expected chained U+E0B0 arrows without legacy U+E0B1 with AGY_STATUSLINE_NERD_FONT=1 for '{id}': {nf_on_str:?}"
            );
        }
        if matches!(
            id,
            "pilled"
                | "catppuccin-pilled"
                | "tokyo-night-pilled"
                | "kanagawa-pilled"
                | "center-pilled"
        ) {
            assert!(
                !plain_str
                    .chars()
                    .any(|c| matches!(c, '\u{e000}'..='\u{f8ff}')),
                "expected Nerd Font Off zero-PUA output for '{id}': {plain_str:?}"
            );
            let nf_on = sandbox
                .base_cmd(&[
                    "preview",
                    "--scenario",
                    "working",
                    "--preset",
                    id,
                    "--width",
                    "160",
                    "--plain",
                ])
                .env("AGY_STATUSLINE_NERD_FONT", "1")
                .output()
                .expect("execute preview with nerd font on");
            assert_eq!(nf_on.status.code(), Some(0));
            let nf_on_str = String::from_utf8(nf_on.stdout).unwrap();
            if id == "center-pilled" {
                assert!(
                    nf_on_str.contains('\u{e0b6}')
                        && nf_on_str.contains('\u{e0b0}')
                        && nf_on_str.contains('\u{e0b2}')
                        && nf_on_str.contains('\u{e0b4}'),
                    "expected mirrored center-pilled caps with AGY_STATUSLINE_NERD_FONT=1: {nf_on_str:?}"
                );
            } else {
                assert!(
                    nf_on_str.contains('\u{e0b6}') && nf_on_str.contains('\u{e0b4}'),
                    "expected rounded pill caps with AGY_STATUSLINE_NERD_FONT=1 for '{id}': {nf_on_str:?}"
                );
            }
        }
        if id == "tokyo-night-detailed" {
            assert_eq!(plain_str.lines().count(), 2);
        }
    }

    assert!(!sandbox.path(".config").exists());
    assert!(!sandbox.path(".cache").exists());
}

#[test]
fn preview_renders_caps_center_mode_and_nerd_font_off_zero_pua() {
    let sandbox = E2eSandbox::new("preview_caps_center_mode");
    let cfg_path = sandbox.path("caps_center.json");
    let cfg_json = r#"{
        "schemaVersion": 1,
        "globals": {
            "default_padding": 0,
            "default_separator": " \uE0B1 ",
            "start_cap": "\uE0B6",
            "end_cap": "\uE0B0",
            "center_mode": "mirror",
            "bg": "blue"
        },
        "lines": [
            {
                "widgets": [
                    { "type": "custom_text", "options": { "text": "LEFT" } },
                    { "type": "custom_text", "options": { "text": "MID" }, "separator": "" },
                    { "type": "flex_spacer" },
                    { "type": "custom_text", "options": { "text": "RIGHT" } }
                ]
            }
        ]
    }"#;
    fs::write(&cfg_path, cfg_json).unwrap();
    let cfg_str = cfg_path.to_str().unwrap();

    // Nerd Font ON: emits left caps (\uE0B6..\uE0B0), PUA separator (\uE0B1), and mirrored right caps (\uE0B2..\uE0B4)
    let on = sandbox
        .base_cmd(&[
            "--config",
            cfg_str,
            "preview",
            "--scenario",
            "working",
            "--width",
            "60",
            "--plain",
        ])
        .env("AGY_STATUSLINE_NERD_FONT", "1")
        .output()
        .expect("execute caps preview with nerd font on");
    assert_eq!(on.status.code(), Some(0));
    let on_str = String::from_utf8(on.stdout).unwrap();
    harness::assert_lines_fit_width(&on_str, 60).unwrap();
    assert!(
        on_str.contains("\u{e0b6}LEFT\u{e0b0} \u{e0b1} \u{e0b6}MID\u{e0b0}"),
        "expected left capsules and PUA separator: {on_str:?}"
    );
    assert!(
        on_str.contains("\u{e0b2}RIGHT\u{e0b4}"),
        "expected mirrored right capsule: {on_str:?}"
    );

    // Nerd Font OFF: zero BMP PUA codepoints, degraded '│' separator, and width preserved
    let off = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "preview",
        "--scenario",
        "working",
        "--width",
        "60",
        "--plain",
    ]);
    assert_eq!(off.status.code(), Some(0));
    let off_str = String::from_utf8(off.stdout).unwrap();
    harness::assert_lines_fit_width(&off_str, 60).unwrap();
    assert!(
        !off_str
            .chars()
            .any(|c| matches!(c, '\u{e000}'..='\u{f8ff}')),
        "expected zero BMP PUA under Nerd Font Off: {off_str:?}"
    );
    assert!(
        off_str.contains(" │ "),
        "expected degraded ' │ ' separator under Nerd Font Off: {off_str:?}"
    );
}
