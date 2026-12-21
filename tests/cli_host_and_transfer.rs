use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use agy_statusline::host::{
    CommandEnv, CommandFormatOptions, CommandStrategy, HookKind, format_hook_command,
};
use serde_json::{Value, json};

static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_agy-statusline")
}

struct TempSandbox {
    root: PathBuf,
}

impl TempSandbox {
    fn new(label: &str) -> Self {
        let seq = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "agy-statusline-cli-e2e-{label}-{}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&root).expect("create temp test sandbox");
        Self { root }
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    fn isolated_cmd(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(bin_path());
        cmd.args(args)
            .env_remove("AGY_STATUSLINE_CONFIG")
            .env_remove("AGY_SETTINGS_PATH")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("XDG_CACHE_HOME")
            .env("AGY_STATUSLINE_NERD_FONT", "0")
            .env("HOME", &self.root)
            .env("USERPROFILE", &self.root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    }

    fn run_null_stdin(&self, args: &[&str]) -> Output {
        self.isolated_cmd(args)
            .output()
            .expect("execute binary with null stdin")
    }

    fn run_with_stdin(&self, args: &[&str], input: &[u8]) -> Output {
        let mut child = self
            .isolated_cmd(args)
            .stdin(Stdio::piped())
            .spawn()
            .expect("spawn binary with piped stdin");
        child
            .stdin
            .as_mut()
            .expect("stdin handle")
            .write_all(input)
            .expect("write stdin payload");
        child.wait_with_output().expect("wait for binary output")
    }
}

impl Drop for TempSandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).expect("read json file")).expect("parse json file")
}

#[test]
fn install_all_partial_update_forward_config_and_uninstall_preserve_siblings() {
    let sandbox = TempSandbox::new("install_uninstall");
    let agy_settings = sandbox.path("agy/settings.json");
    let custom_cfg = sandbox.path("cfg/custom.json");
    let agy_str = agy_settings.to_str().unwrap();
    let cfg_str = custom_cfg.to_str().unwrap();

    fs::create_dir_all(agy_settings.parent().unwrap()).unwrap();
    fs::write(
        &agy_settings,
        serde_json::to_vec_pretty(&json!({
            "theme": "tokyo-night",
            "telemetry": false
        }))
        .unwrap(),
    )
    .unwrap();

    // 1. Install both hooks with --padding 1 --stack-with-default.
    let install_all = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "install",
        "--all",
        "--padding",
        "1",
        "--stack-with-default",
        "--command-strategy",
        "bare",
        "--agy-settings",
        agy_str,
    ]);
    assert_eq!(install_all.status.code(), Some(0));
    assert!(install_all.stderr.is_empty());
    let install_stdout = String::from_utf8(install_all.stdout).unwrap();
    assert!(install_stdout.contains("statusLine: installed"));
    assert!(install_stdout.contains("title: installed"));

    let doc1 = read_json(&agy_settings);
    assert_eq!(doc1["theme"], json!("tokyo-night"));
    assert_eq!(doc1["telemetry"], json!(false));
    assert!(!doc1["statusLine"].is_boolean());
    assert!(!doc1["title"].is_boolean());
    assert_eq!(
        doc1["statusLine"],
        json!({
            "type": "command",
            "command": "agy-statusline",
            "enabled": true,
            "padding": 1,
            "stack_with_default": true
        })
    );
    assert_eq!(
        doc1["title"],
        json!({
            "type": "command",
            "command": "agy-statusline --title",
            "enabled": true
        })
    );

    // 2. Partial update with --forward-config and --padding 2 preserves stack_with_default: true.
    let forward = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "install",
        "--status-line",
        "--padding",
        "2",
        "--command-strategy",
        "bare",
        "--forward-config",
        "--agy-settings",
        agy_str,
    ]);
    assert_eq!(forward.status.code(), Some(0));
    assert!(forward.stderr.is_empty());

    let expected_forward_cmd = format_hook_command(
        HookKind::StatusLine,
        &CommandFormatOptions {
            strategy: CommandStrategy::BareName,
            config_path: Some(custom_cfg.clone()),
        },
        &CommandEnv {
            path_env: None,
            current_exe: None,
            is_windows: cfg!(windows),
        },
    )
    .unwrap();
    let doc2 = read_json(&agy_settings);
    assert_eq!(
        doc2["statusLine"],
        json!({
            "type": "command",
            "command": expected_forward_cmd,
            "enabled": true,
            "padding": 2,
            "stack_with_default": true
        })
    );

    // 3. Uninstall --status-line removes statusLine while preserving title and unrelated keys.
    let uninstall_sl =
        sandbox.run_null_stdin(&["--config", cfg_str, "uninstall", "--agy-settings", agy_str]);
    assert_eq!(uninstall_sl.status.code(), Some(0));
    assert!(uninstall_sl.stderr.is_empty());

    let doc3 = read_json(&agy_settings);
    assert!(doc3.get("statusLine").is_none());
    assert_eq!(doc3["title"], doc1["title"]);
    assert_eq!(doc3["theme"], json!("tokyo-night"));
}

#[test]
fn external_hook_conflict_requires_force_and_restore_previous_recovers_sidecar() {
    let sandbox = TempSandbox::new("conflict_restore");
    let agy_settings = sandbox.path("agy/settings.json");
    let cfg_path = sandbox.path("cfg/settings.json");
    let agy_str = agy_settings.to_str().unwrap();
    let cfg_str = cfg_path.to_str().unwrap();

    fs::create_dir_all(agy_settings.parent().unwrap()).unwrap();
    let external_hook = json!({
        "type": "command",
        "command": "node /tmp/my-custom-status.js",
        "enabled": true,
        "extra": { "nested": 42 }
    });
    let seed_bytes = serde_json::to_vec_pretty(&json!({
        "theme": "light",
        "statusLine": external_hook.clone()
    }))
    .unwrap();
    fs::write(&agy_settings, &seed_bytes).unwrap();

    // Unforced install fails with exit 1 and advises --force without modifying settings.json.
    let unforced_install = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "install",
        "--command-strategy",
        "bare",
        "--agy-settings",
        agy_str,
    ]);
    assert_eq!(unforced_install.status.code(), Some(1));
    assert!(
        String::from_utf8(unforced_install.stderr)
            .unwrap()
            .contains("--force")
    );
    assert_eq!(fs::read(&agy_settings).unwrap(), seed_bytes);

    // Unforced uninstall also fails with exit 1 and advises --force.
    let unforced_uninstall =
        sandbox.run_null_stdin(&["--config", cfg_str, "uninstall", "--agy-settings", agy_str]);
    assert_eq!(unforced_uninstall.status.code(), Some(1));
    assert!(
        String::from_utf8(unforced_uninstall.stderr)
            .unwrap()
            .contains("--force")
    );
    assert_eq!(fs::read(&agy_settings).unwrap(), seed_bytes);

    // Forced install snapshots external hook and writes agy-statusline.
    let forced_install = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "install",
        "--force",
        "--command-strategy",
        "bare",
        "--agy-settings",
        agy_str,
    ]);
    assert_eq!(forced_install.status.code(), Some(0));
    assert!(forced_install.stderr.is_empty());

    let after_install = read_json(&agy_settings);
    assert_eq!(
        after_install["statusLine"]["command"],
        json!("agy-statusline")
    );

    // Uninstall --restore-previous recovers exact external block and clears sidecar slot.
    let restore = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "uninstall",
        "--restore-previous",
        "--agy-settings",
        agy_str,
    ]);
    assert_eq!(restore.status.code(), Some(0));
    assert!(restore.stderr.is_empty());

    let restored = read_json(&agy_settings);
    assert_eq!(restored["statusLine"], external_hook);
    assert_eq!(restored["theme"], json!("light"));

    let sidecar = read_json(&sandbox.path("cfg/host-displaced-hooks.json"));
    assert!(sidecar.get("statusLine").is_none());
}

#[test]
fn export_import_merge_custom_command_guard_and_corrupt_backup_e2e() {
    let sandbox = TempSandbox::new("export_import");
    let cfg_path = sandbox.path("cfg/settings.json");
    let export_out = sandbox.path("exports/portable.json");
    let full_import = sandbox.path("imports/full.json");
    let custom_import = sandbox.path("imports/custom.json");
    let cfg_str = cfg_path.to_str().unwrap();

    fs::create_dir_all(cfg_path.parent().unwrap()).unwrap();
    fs::create_dir_all(full_import.parent().unwrap()).unwrap();

    fs::write(
        &cfg_path,
        serde_json::to_vec_pretty(&json!({
            "schemaVersion": 1,
            "_local": { "host": "dev-mac" },
            "globals": { "minimalist": false, "default_separator": " :: " },
            "lines": [
                { "widgets": [{ "type": "agent_state" }] }
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    // 1. Export to stdout and to file, verifying _local stripped.
    let exp_stdout = sandbox.run_null_stdin(&["--config", cfg_str, "export"]);
    assert_eq!(exp_stdout.status.code(), Some(0));
    assert!(exp_stdout.stderr.is_empty());
    let exported_val: Value = serde_json::from_slice(&exp_stdout.stdout).unwrap();
    assert_eq!(exported_val["schemaVersion"], json!(1));
    assert!(exported_val.get("_local").is_none());
    assert_eq!(exported_val["globals"]["default_separator"], json!(" :: "));

    let exp_file = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "export",
        "--output",
        export_out.to_str().unwrap(),
    ]);
    assert_eq!(exp_file.status.code(), Some(0));
    assert_eq!(read_json(&export_out), exported_val);

    // 2. Replace import from file, then Merge import from stdin `-`.
    fs::write(
        &full_import,
        serde_json::to_vec_pretty(&json!({
            "schemaVersion": 1,
            "globals": { "minimalist": false, "default_separator": " | " },
            "lines": [
                { "widgets": [{ "type": "cwd" }, { "type": "model" }] }
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    let replace_res =
        sandbox.run_null_stdin(&["--config", cfg_str, "import", full_import.to_str().unwrap()]);
    assert_eq!(replace_res.status.code(), Some(0));

    let merge_res = sandbox.run_with_stdin(
        &["--config", cfg_str, "import", "-", "--merge"],
        br#"{"globals":{"minimalist":true}}"#,
    );
    assert_eq!(merge_res.status.code(), Some(0));
    assert!(merge_res.stderr.is_empty());

    let merged = read_json(&cfg_path);
    assert_eq!(merged["globals"]["minimalist"], json!(true));
    assert_eq!(merged["globals"]["default_separator"], json!(" | "));
    assert_eq!(merged["lines"][0]["widgets"].as_array().unwrap().len(), 2);

    // 3. v2 custom_command import blocked without --allow-custom-commands, succeeds with it.
    fs::write(
        &custom_import,
        serde_json::to_vec_pretty(&json!({
            "schemaVersion": 1,
            "lines": [
                {
                    "widgets": [
                        { "type": "cwd" },
                        { "type": "custom_command", "options": { "command": "uptime" } }
                    ]
                }
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    let blocked_cc = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "import",
        custom_import.to_str().unwrap(),
    ]);
    assert_eq!(blocked_cc.status.code(), Some(1));
    let cc_stderr = String::from_utf8(blocked_cc.stderr).unwrap();
    assert!(cc_stderr.contains("lines[0].widgets[1]"));
    assert!(cc_stderr.contains("--allow-custom-commands"));

    let allowed_cc = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "import",
        custom_import.to_str().unwrap(),
        "--allow-custom-commands",
    ]);
    assert_eq!(allowed_cc.status.code(), Some(0));

    // 4. Corrupt config blocks both export and unflagged import; --overwrite-corrupt backs up.
    let corrupt_bytes = b"{broken config json";
    fs::write(&cfg_path, corrupt_bytes).unwrap();

    let corrupt_export = sandbox.run_null_stdin(&["--config", cfg_str, "export"]);
    assert_eq!(corrupt_export.status.code(), Some(1));
    assert!(!corrupt_export.stderr.is_empty());
    assert_eq!(fs::read(&cfg_path).unwrap(), corrupt_bytes);

    let corrupt_import_blocked =
        sandbox.run_null_stdin(&["--config", cfg_str, "import", full_import.to_str().unwrap()]);
    assert_eq!(corrupt_import_blocked.status.code(), Some(1));
    assert!(
        String::from_utf8(corrupt_import_blocked.stderr)
            .unwrap()
            .contains("--overwrite-corrupt")
    );
    assert_eq!(fs::read(&cfg_path).unwrap(), corrupt_bytes);

    let corrupt_import_ok = sandbox.run_null_stdin(&[
        "--config",
        cfg_str,
        "import",
        full_import.to_str().unwrap(),
        "--overwrite-corrupt",
    ]);
    assert_eq!(corrupt_import_ok.status.code(), Some(0));
    assert!(corrupt_import_ok.stderr.is_empty());

    let corrupt_backups: Vec<_> = fs::read_dir(cfg_path.parent().unwrap())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().contains(".corrupt."))
        .collect();
    assert_eq!(corrupt_backups.len(), 1);
    assert_eq!(fs::read(corrupt_backups[0].path()).unwrap(), corrupt_bytes);
}

#[test]
fn invalid_subcommand_flags_exit_two_under_null_stdin_while_piped_invalid_flags_exit_zero() {
    let sandbox = TempSandbox::new("error_routing");

    for args in [
        &["install", "--unknown-flag"][..],
        &["--config", "/tmp/c.json", "install", "--unknown-flag"][..],
        &["--config=/tmp/c.json", "uninstall", "--bogus"][..],
        &["export", "--bogus"][..],
        &["import"][..],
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
