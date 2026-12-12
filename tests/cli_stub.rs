mod harness;

use std::fs;
use std::process::Command;

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_agy-statusline")
}

#[test]
fn version_flag_prints_semver_and_exits_zero() {
    let output = Command::new(bin_path())
        .arg("--version")
        .output()
        .expect("failed to run --version");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout must be UTF-8");
    assert!(stdout.contains("agy-statusline"));
    assert!(stdout.contains(env!("CARGO_PKG_VERSION")));
    assert!(output.stderr.is_empty());
}

#[test]
fn piped_status_line_exits_zero_without_terminal_control_sequences() {
    let payload = br#"{"session_id":"test-1","agent_state":"IDLE","terminal_width":120}"#;
    let result = harness::run_piped_isolated(&[], payload);

    assert_eq!(result.exit_code, Some(0));
    assert!(result.stderr.is_empty());
    assert!(!result.stdout.is_empty());
    harness::assert_no_terminal_control_sequences(&result.stdout)
        .expect("piped statusLine must not emit terminal control sequences");
    harness::assert_lines_fit_width(&result.stdout, 120)
        .expect("piped statusLine must fit terminal_width");
    assert!(harness::strip_ansi(&result.stdout).contains("IDLE"));
}

#[test]
fn piped_title_flag_exits_zero_with_plain_single_line_output() {
    let payload =
        br#"{"session_id":"test-2","conversation_title":"Refactor CLI","terminal_width":80}"#;
    let result = harness::run_piped_isolated(&["--title"], payload);

    assert_eq!(result.exit_code, Some(0));
    assert!(result.stderr.is_empty());
    assert!(!result.stdout.is_empty());
    harness::assert_plain_text_title(&result.stdout)
        .expect("--title output must be clean single-line plain text");
}

#[test]
fn piped_empty_malformed_non_utf8_and_invalid_flags_always_exit_zero() {
    let inputs: [&[u8]; 3] = [b"", b"{malformed json", &[0xff, 0xfe, 0x00, 0x80]];

    for input in inputs {
        let status_out = harness::run_piped_isolated(&[], input);
        assert_eq!(status_out.exit_code, Some(0));
        assert!(status_out.stderr.is_empty());
        harness::assert_no_terminal_control_sequences(&status_out.stdout)
            .expect("degraded statusLine must not emit terminal control sequences");

        let title_out = harness::run_piped_isolated(&["--title"], input);
        assert_eq!(title_out.exit_code, Some(0));
        assert!(title_out.stderr.is_empty());
        harness::assert_plain_text_title(&title_out.stdout)
            .expect("degraded --title must remain plain text");
    }

    let invalid_flag = harness::run_piped_isolated(&["--unrecognized-piped-flag"], b"{}");
    assert_eq!(invalid_flag.exit_code, Some(0));
    assert!(invalid_flag.stderr.is_empty());
}

#[test]
fn piped_degraded_config_surfaces_badge_on_status_line_only() {
    let dir = std::env::temp_dir().join(format!(
        "agy-statusline-cli-stub-corrupt-{}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    let cfg_path = dir.join("corrupt.json");
    let raw_corrupt = "{invalid config json";
    fs::write(&cfg_path, raw_corrupt).expect("write corrupt config");
    let cfg_str = cfg_path.to_str().expect("utf8 path");

    let payload = br#"{"agent_state":"WORKING","terminal_width":100}"#;

    let status = harness::run_piped_isolated(&["--config", cfg_str], payload);
    assert_eq!(status.exit_code, Some(0));
    assert!(status.stderr.is_empty());
    harness::assert_no_terminal_control_sequences(&status.stdout)
        .expect("degraded statusLine must not emit terminal control sequences");
    let first_line_plain = harness::strip_ansi(status.stdout.lines().next().unwrap_or(""));
    assert!(
        first_line_plain.contains("[!CFG]"),
        "expected [!CFG] on statusLine line 1, got: {first_line_plain:?}"
    );

    let title = harness::run_piped_isolated(&["--config", cfg_str, "--title"], payload);
    assert_eq!(title.exit_code, Some(0));
    assert!(title.stderr.is_empty());
    harness::assert_plain_text_title(&title.stdout)
        .expect("degraded --title must remain plain text");
    assert!(!title.stdout.contains("[!CFG]"));

    assert_eq!(
        fs::read_to_string(&cfg_path).expect("read corrupt config"),
        raw_corrupt
    );
    let _ = fs::remove_dir_all(&dir);
}
