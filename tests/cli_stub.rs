use std::io::Write;
use std::process::{Command, Output, Stdio};

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_agy-statusline")
}

fn run_piped(args: &[&str], stdin_bytes: &[u8]) -> Output {
    let mut child = Command::new(bin_path())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn agy-statusline binary");

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(stdin_bytes)
            .expect("failed to write stdin payload");
    }

    child
        .wait_with_output()
        .expect("failed to wait for agy-statusline binary")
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
    let output = run_piped(&[], payload);

    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8(output.stdout).expect("stdout must be UTF-8");
    assert!(
        !stdout.contains('\x1b'),
        "piped stub must not emit escape sequences: {stdout:?}"
    );
}

#[test]
fn piped_title_flag_exits_zero_with_plain_single_line_output() {
    let payload =
        br#"{"session_id":"test-2","conversation_title":"Refactor CLI","terminal_width":80}"#;
    let output = run_piped(&["--title"], payload);

    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8(output.stdout).expect("stdout must be UTF-8");
    let trimmed = stdout
        .strip_suffix("\r\n")
        .or_else(|| stdout.strip_suffix('\n'))
        .unwrap_or(&stdout);
    assert!(
        !trimmed.contains('\n') && !trimmed.contains('\r'),
        "--title output must be at most one line: {stdout:?}"
    );
    assert!(
        !trimmed.chars().any(char::is_control),
        "--title output must not contain control characters or ANSI escapes: {stdout:?}"
    );
}

#[test]
fn piped_empty_malformed_and_non_utf8_stdin_always_exit_zero() {
    let inputs: [&[u8]; 3] = [b"", b"{malformed json", &[0xff, 0xfe, 0x00, 0x80]];

    for input in inputs {
        let status_out = run_piped(&[], input);
        assert!(status_out.status.success());
        assert!(status_out.stderr.is_empty());

        let title_out = run_piped(&["--title"], input);
        assert!(title_out.status.success());
        assert!(title_out.stderr.is_empty());
    }
}
