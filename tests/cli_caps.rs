mod harness;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use agy_statusline::config::{LOCAL_METADATA_KEY, builtin_cap_shapes};
use serde_json::{Value, json};

static CAPS_E2E_COUNTER: AtomicU64 = AtomicU64::new(0);

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_agy-statusline")
}

struct CapsSandbox {
    root: PathBuf,
}

impl CapsSandbox {
    fn new(label: &str) -> Self {
        let seq = CAPS_E2E_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "agy-statusline-caps-e2e-{label}-{}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&root).expect("create caps e2e sandbox");
        Self { root }
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    fn run(&self, args: &[&str], nerd_font: &str) -> Output {
        Command::new(bin_path())
            .args(args)
            .env_remove("AGY_STATUSLINE_CONFIG")
            .env_remove("AGY_SETTINGS_PATH")
            .env_remove("AGY_STATUSLINE_CACHE_DIR")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("XDG_CACHE_HOME")
            .env_remove("APPDATA")
            .env_remove("LOCALAPPDATA")
            .env_remove("NO_COLOR")
            .env_remove("COLUMNS")
            .env("AGY_STATUSLINE_NERD_FONT", nerd_font)
            .env("HOME", &self.root)
            .env("USERPROFILE", &self.root)
            .env("COLORTERM", "truecolor")
            .env("TERM", "xterm-256color")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .expect("execute agy-statusline")
    }
}

impl Drop for CapsSandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).expect("read json")).expect("parse json")
}

#[test]
fn caps_list_and_show_read_only_e2e() {
    let sandbox = CapsSandbox::new("list_show");
    let cfg_path = sandbox.path("cfg/settings.json");
    let cfg_str = cfg_path.to_str().unwrap();

    // Plain list prints all 17 recipes grouped by category.
    let list_plain = sandbox.run(&["caps", "list"], "0");
    assert_eq!(list_plain.status.code(), Some(0));
    assert!(list_plain.stderr.is_empty());
    let list_plain_str = String::from_utf8(list_plain.stdout).unwrap();
    for recipe in builtin_cap_shapes() {
        assert!(list_plain_str.contains(recipe.id), "missing {}", recipe.id);
    }

    // JSON list outputs 17 entries.
    let list_json = sandbox.run(&["caps", "list", "--json"], "0");
    assert_eq!(list_json.status.code(), Some(0));
    assert!(list_json.stderr.is_empty());
    let recipes: Value = serde_json::from_slice(&list_json.stdout).unwrap();
    assert_eq!(recipes.as_array().unwrap().len(), 17);

    // Show on missing config is strictly read-only.
    let show_missing = sandbox.run(&["--config", cfg_str, "caps", "show", "--json"], "0");
    assert_eq!(show_missing.status.code(), Some(0));
    assert!(show_missing.stderr.is_empty());
    let show_val: Value = serde_json::from_slice(&show_missing.stdout).unwrap();
    assert_eq!(show_val["recipe"], json!("none"));
    assert!(!cfg_path.parent().unwrap().exists());

    // Show on corrupt config exits 1 and never modifies disk.
    fs::create_dir_all(cfg_path.parent().unwrap()).unwrap();
    let corrupt_bytes = b"{broken json";
    fs::write(&cfg_path, corrupt_bytes).unwrap();
    let show_corrupt = sandbox.run(&["--config", cfg_str, "caps", "show"], "0");
    assert_eq!(show_corrupt.status.code(), Some(1));
    assert!(show_corrupt.stdout.is_empty());
    assert!(!show_corrupt.stderr.is_empty());
    assert_eq!(fs::read(&cfg_path).unwrap(), corrupt_bytes);
}

#[test]
fn caps_apply_set_clear_round_trip_and_local_preservation_e2e() {
    let sandbox = CapsSandbox::new("mutate");
    let cfg_path = sandbox.path("settings.json");
    let cfg_str = cfg_path.to_str().unwrap();

    fs::write(
        &cfg_path,
        serde_json::to_vec_pretty(&json!({
            "schemaVersion": 1,
            "_local": { "host": "studio", "owner": "dev" },
            "globals": {
                "fg": "#cdd6f4",
                "palette": {
                    "surface": "#313244",
                    "surface_alt": "#45475a"
                }
            },
            "lines": [
                {
                    "widgets": [
                        { "type": "agent_state" },
                        { "type": "cwd" }
                    ]
                }
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    // Unknown recipe fails exit 1.
    let unknown = sandbox.run(&["--config", cfg_str, "caps", "apply", "nope"], "1");
    assert_eq!(unknown.status.code(), Some(1));
    assert!(
        String::from_utf8(unknown.stderr)
            .unwrap()
            .contains("unknown cap shape recipe")
    );

    // Apply pill and verify via caps show --json.
    let apply_pill = sandbox.run(
        &[
            "--config",
            cfg_str,
            "caps",
            "apply",
            "pill",
            "--center-mode",
            "mirror",
        ],
        "1",
    );
    assert_eq!(apply_pill.status.code(), Some(0));
    assert!(apply_pill.stderr.is_empty());

    let show_pill = sandbox.run(&["--config", cfg_str, "caps", "show", "--json"], "1");
    assert_eq!(show_pill.status.code(), Some(0));
    let show_pill_val: Value = serde_json::from_slice(&show_pill.stdout).unwrap();
    assert_eq!(show_pill_val["recipe"], json!("pill"));
    assert_eq!(show_pill_val["start_cap"], json!("\u{e0b6}"));
    assert_eq!(show_pill_val["end_cap"], json!("\u{e0b4}"));
    assert_eq!(show_pill_val["center_mode"], json!("mirror"));
    assert_eq!(show_pill_val["default_padding"], json!(0));
    assert_eq!(show_pill_val["default_separator"], json!(" "));

    let saved = read_json(&cfg_path);
    assert_eq!(saved[LOCAL_METADATA_KEY]["host"], json!("studio"));
    assert_eq!(saved["globals"]["fg"], json!("#cdd6f4"));
    assert_eq!(saved["globals"]["palette"]["surface"], json!("#313244"));

    // --keep-spacing preserves custom spacing on apply.
    let apply_keep = sandbox.run(
        &[
            "--config",
            cfg_str,
            "caps",
            "apply",
            "powerline",
            "--fill",
            "on",
            "--keep-spacing",
        ],
        "1",
    );
    assert_eq!(apply_keep.status.code(), Some(0));
    let show_pl: Value = serde_json::from_slice(
        &sandbox
            .run(&["--config", cfg_str, "caps", "show", "--json"], "1")
            .stdout,
    )
    .unwrap();
    assert_eq!(show_pl["recipe"], json!("powerline"));
    assert_eq!(show_pl["cap_join"], json!("chained"));
    assert_eq!(show_pl["capsule_fill"], json!("on"));
    assert_eq!(show_pl["default_padding"], json!(0));
    assert_eq!(show_pl["default_separator"], json!(" "));

    // caps set --single in chained mode sets end_cap and clears start_cap.
    let set_chained = sandbox.run(
        &[
            "--config", cfg_str, "caps", "set", "--single", "\u{e0b8}", "--join", "chained",
        ],
        "1",
    );
    assert_eq!(set_chained.status.code(), Some(0));
    let show_chained: Value = serde_json::from_slice(
        &sandbox
            .run(&["--config", cfg_str, "caps", "show", "--json"], "1")
            .stdout,
    )
    .unwrap();
    assert_eq!(show_chained["recipe"], json!("powerline-slant"));
    assert!(show_chained["start_cap"].is_null());
    assert_eq!(show_chained["end_cap"], json!("\u{e0b8}"));
    assert_eq!(show_chained["cap_join"], json!("chained"));

    // caps set --single standalone sets both caps.
    let set_standalone = sandbox.run(
        &[
            "--config",
            cfg_str,
            "caps",
            "set",
            "--single",
            "\u{e0b0}",
            "--join",
            "standalone",
        ],
        "1",
    );
    assert_eq!(set_standalone.status.code(), Some(0));
    let show_ribbon: Value = serde_json::from_slice(
        &sandbox
            .run(&["--config", cfg_str, "caps", "show", "--json"], "1")
            .stdout,
    )
    .unwrap();
    assert_eq!(show_ribbon["recipe"], json!("ribbon"));
    assert_eq!(show_ribbon["start_cap"], json!("\u{e0b0}"));
    assert_eq!(show_ribbon["end_cap"], json!("\u{e0b0}"));

    // caps set clearing individual cap via "".
    let clear_start = sandbox.run(&["--config", cfg_str, "caps", "set", "--start", ""], "1");
    assert_eq!(clear_start.status.code(), Some(0));
    let show_custom: Value = serde_json::from_slice(
        &sandbox
            .run(&["--config", cfg_str, "caps", "show", "--json"], "1")
            .stdout,
    )
    .unwrap();
    assert_eq!(show_custom["recipe"], json!("custom"));
    assert!(show_custom["start_cap"].is_null());
    assert_eq!(show_custom["end_cap"], json!("\u{e0b0}"));

    // caps set without flags exits 1.
    let set_none = sandbox.run(&["--config", cfg_str, "caps", "set"], "1");
    assert_eq!(set_none.status.code(), Some(1));
    assert!(!set_none.stderr.is_empty());

    // caps clear --keep-spacing preserves spacing, then plain caps clear resets spacing.
    let clr_keep = sandbox.run(
        &["--config", cfg_str, "caps", "clear", "--keep-spacing"],
        "1",
    );
    assert_eq!(clr_keep.status.code(), Some(0));
    let show_clr_keep: Value = serde_json::from_slice(
        &sandbox
            .run(&["--config", cfg_str, "caps", "show", "--json"], "1")
            .stdout,
    )
    .unwrap();
    assert_eq!(show_clr_keep["recipe"], json!("none"));
    assert_eq!(show_clr_keep["center_mode"], json!("off"));
    assert_eq!(show_clr_keep["default_padding"], json!(0));
    assert_eq!(show_clr_keep["default_separator"], json!(" "));

    let clr_full = sandbox.run(&["--config", cfg_str, "caps", "clear"], "1");
    assert_eq!(clr_full.status.code(), Some(0));
    let final_cfg = read_json(&cfg_path);
    assert_eq!(final_cfg[LOCAL_METADATA_KEY]["owner"], json!("dev"));
    assert_eq!(final_cfg["globals"]["default_padding"], json!(1));
    assert_eq!(final_cfg["globals"]["default_separator"], json!(" | "));
}

#[test]
fn caps_corrupt_guard_and_non_tty_exit_two_routing_e2e() {
    let sandbox = CapsSandbox::new("errors");
    let cfg_path = sandbox.path("settings.json");
    let cfg_str = cfg_path.to_str().unwrap();
    let corrupt_bytes = b"{invalid";
    fs::write(&cfg_path, corrupt_bytes).unwrap();

    for argv in [
        vec!["--config", cfg_str, "caps", "apply", "pill"],
        vec!["--config", cfg_str, "caps", "set", "--start", "["],
        vec!["--config", cfg_str, "caps", "clear"],
    ] {
        let out = sandbox.run(&argv, "0");
        assert_eq!(out.status.code(), Some(1), "expected exit 1 for {argv:?}");
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
        assert_eq!(fs::read(&cfg_path).unwrap(), corrupt_bytes);
    }

    // Invalid flags / conflicting flags under non-TTY stdin exit 2 with clap error on stderr.
    for argv in [
        vec!["caps", "--unknown-flag"],
        vec!["caps", "apply"],
        vec!["caps", "set", "--single", "x", "--start", "y"],
        vec!["caps", "set", "--single", "x", "--end", "z"],
    ] {
        let out = sandbox.run(&argv, "0");
        assert_eq!(out.status.code(), Some(2), "expected exit 2 for {argv:?}");
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
    }
}

#[test]
fn caps_apply_renders_in_preview_e2e() {
    let sandbox = CapsSandbox::new("preview");
    let cfg_path = sandbox.path("settings.json");
    let cfg_str = cfg_path.to_str().unwrap();

    let apply_out = sandbox.run(&["--config", cfg_str, "caps", "apply", "pill"], "1");
    assert_eq!(apply_out.status.code(), Some(0));

    let preview_nf_on = sandbox.run(
        &[
            "--config",
            cfg_str,
            "preview",
            "--scenario",
            "working",
            "--width",
            "120",
        ],
        "1",
    );
    assert_eq!(preview_nf_on.status.code(), Some(0));
    assert!(preview_nf_on.stderr.is_empty());
    let rendered_on = String::from_utf8(preview_nf_on.stdout).unwrap();
    harness::assert_no_terminal_control_sequences(&rendered_on).unwrap();
    let plain_on = harness::strip_ansi(&rendered_on);
    assert!(
        plain_on.contains('\u{e0b6}'),
        "expected pill start cap in {plain_on:?}"
    );
    assert!(
        plain_on.contains('\u{e0b4}'),
        "expected pill end cap in {plain_on:?}"
    );

    // Apply ASCII outline wrap `brackets` and preview with NF off.
    let apply_brackets = sandbox.run(&["--config", cfg_str, "caps", "apply", "brackets"], "0");
    assert_eq!(apply_brackets.status.code(), Some(0));
    let preview_brackets = sandbox.run(
        &[
            "--config",
            cfg_str,
            "preview",
            "--scenario",
            "working",
            "--width",
            "120",
            "--plain",
        ],
        "0",
    );
    assert_eq!(preview_brackets.status.code(), Some(0));
    let plain_brackets = String::from_utf8(preview_brackets.stdout).unwrap();
    assert!(plain_brackets.contains('['));
    assert!(plain_brackets.contains(']'));
    assert!(
        !plain_brackets
            .chars()
            .any(|ch| matches!(ch, '\u{e000}'..='\u{f8ff}')),
        "unexpected PUA glyph with NF off: {plain_brackets:?}"
    );
}
