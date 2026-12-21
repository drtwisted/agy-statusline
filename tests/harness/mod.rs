#![allow(dead_code)]

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

const PAYLOAD_FIXTURES: [&str; 12] = [
    "idle.json",
    "working.json",
    "tool_use.json",
    "tool_confirmation_pending.json",
    "error.json",
    "narrow_terminal_40.json",
    "wide_terminal_160.json",
    "minimal_omitted_fields.json",
    "non_git_vcs_jj.json",
    "non_git_vcs_hg.json",
    "quota_buckets_and_cost.json",
    "antigravity_live_quota.json",
];

const TRANSCRIPT_FIXTURES: [&str; 3] =
    ["valid_line1.jsonl", "empty.jsonl", "malformed_line1.jsonl"];

/// Result of running the `agy-statusline` binary with piped `stdin`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipedRunResult {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub duration: Duration,
}

/// Returns the root `tests/fixtures` directory path.
#[must_use]
pub fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Returns all 12 canonical payload fixture filenames.
#[must_use]
pub const fn all_payload_fixture_names() -> &'static [&'static str] {
    &PAYLOAD_FIXTURES
}

/// Returns all 3 canonical transcript fixture filenames.
#[must_use]
pub const fn all_transcript_fixture_names() -> &'static [&'static str] {
    &TRANSCRIPT_FIXTURES
}

/// Resolves the path to a named payload fixture under `tests/fixtures/payloads/`.
#[must_use]
pub fn payload_fixture_path(name: &str) -> PathBuf {
    fixtures_dir().join("payloads").join(name)
}

/// Reads a named payload fixture as raw bytes.
pub fn read_payload_fixture(name: &str) -> Vec<u8> {
    let path = payload_fixture_path(name);
    fs::read(&path).unwrap_or_else(|err| panic!("failed to read payload fixture {path:?}: {err}"))
}

/// Resolves the path to a named transcript fixture under `tests/fixtures/transcripts/`.
#[must_use]
pub fn transcript_fixture_path(name: &str) -> PathBuf {
    fixtures_dir().join("transcripts").join(name)
}

/// Reads a named transcript fixture as UTF-8 text.
pub fn read_transcript_fixture(name: &str) -> String {
    let path = transcript_fixture_path(name);
    fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read transcript fixture {path:?}: {err}"))
}

/// Runs the compiled `agy-statusline` binary with piped `stdin` and captures outputs & duration.
pub fn run_piped(args: &[&str], stdin_bytes: &[u8]) -> PipedRunResult {
    run_piped_configured(args, stdin_bytes, |_| {})
}

/// Runs the compiled `agy-statusline` binary with piped `stdin` under deterministic config,
/// cache, color, and `PATH` isolation so golden snapshots match across machines and CI.
pub fn run_piped_isolated(args: &[&str], stdin_bytes: &[u8]) -> PipedRunResult {
    let isolated_root = std::env::temp_dir().join("agy-statusline-test-isolated");
    let missing_config = isolated_root.join("missing-config").join("settings.json");
    let cache_home = isolated_root.join("cache");

    run_piped_configured(args, stdin_bytes, |cmd| {
        cmd.env("AGY_STATUSLINE_CONFIG", &missing_config)
            .env("HOME", "/Users/dev")
            .env("USERPROFILE", "/Users/dev")
            .env("XDG_CACHE_HOME", &cache_home)
            .env("COLORTERM", "truecolor")
            .env("TERM", "xterm-256color")
            .env("PATH", "")
            .env("AGY_STATUSLINE_NERD_FONT", "0")
            .env_remove("AGY_STATUSLINE_CACHE_DIR")
            .env_remove("LOCALAPPDATA")
            .env_remove("APPDATA")
            .env_remove("NO_COLOR")
            .env_remove("COLUMNS")
            .env_remove("XDG_CONFIG_HOME");
    })
}

fn run_piped_configured(
    args: &[&str],
    stdin_bytes: &[u8],
    configure: impl FnOnce(&mut Command),
) -> PipedRunResult {
    let bin = env!("CARGO_BIN_EXE_agy-statusline");
    let start = Instant::now();

    let mut cmd = Command::new(bin);
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure(&mut cmd);

    let mut child = cmd
        .spawn()
        .unwrap_or_else(|err| panic!("failed to spawn {bin}: {err}"));

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(stdin_bytes)
            .expect("failed to write stdin bytes to agy-statusline");
    }

    let output = child
        .wait_with_output()
        .expect("failed to wait for agy-statusline process");
    let duration = start.elapsed();

    let stdout = String::from_utf8(output.stdout).expect("binary stdout must be valid UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("binary stderr must be valid UTF-8");

    PipedRunResult {
        exit_code: output.status.code(),
        stdout,
        stderr,
        duration,
    }
}

/// Strips ANSI escape sequences (CSI, OSC/OSC-8 hyperlinks, DCS/APC/PM/SOS, and ESC sequences).
#[must_use]
pub fn strip_ansi(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut chunk_start = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] != 0x1b {
            i += 1;
            continue;
        }

        if chunk_start < i {
            out.push_str(&input[chunk_start..i]);
        }

        i = skip_escape_sequence(bytes, i);
        chunk_start = i;
    }

    if chunk_start < bytes.len() {
        out.push_str(&input[chunk_start..]);
    }

    out
}

fn skip_escape_sequence(bytes: &[u8], esc_idx: usize) -> usize {
    let len = bytes.len();
    let next = esc_idx + 1;
    if next >= len {
        return len;
    }

    match bytes[next] {
        // CSI: ESC [ ... (0x20..=0x3F)* (0x40..=0x7E)
        b'[' => {
            let mut j = next + 1;
            while j < len && matches!(bytes[j], 0x20..=0x3f) {
                j += 1;
            }
            if j < len && matches!(bytes[j], 0x40..=0x7e) {
                j + 1
            } else {
                j
            }
        }
        // OSC: ESC ] ... (BEL | ESC \)
        b']' => skip_until_bel_or_st(bytes, next + 1, true),
        // DCS (P), SOS (X), PM (^), APC (_): ESC <type> ... (ESC \)
        b'P' | b'X' | b'^' | b'_' => skip_until_bel_or_st(bytes, next + 1, false),
        // nF escape sequences: ESC (0x20..=0x2F)+ (0x30..=0x7E)
        0x20..=0x2f => {
            let mut j = next + 1;
            while j < len && matches!(bytes[j], 0x20..=0x2f) {
                j += 1;
            }
            if j < len && matches!(bytes[j], 0x30..=0x7e) {
                j + 1
            } else {
                j
            }
        }
        // 2-byte ESC sequence: ESC (0x30..=0x7E)
        0x30..=0x7e => next + 1,
        // Lone ESC before non-escape byte
        _ => next,
    }
}

fn skip_until_bel_or_st(bytes: &[u8], start: usize, allow_bel: bool) -> usize {
    let mut j = start;
    while j < bytes.len() {
        if allow_bel && bytes[j] == 0x07 {
            return j + 1;
        }
        if bytes[j] == 0x1b && j + 1 < bytes.len() && bytes[j + 1] == b'\\' {
            return j + 2;
        }
        j += 1;
    }
    bytes.len()
}

/// Computes terminal cell display width after stripping ANSI escape sequences.
#[must_use]
pub fn display_width(input: &str) -> usize {
    let plain = strip_ansi(input);
    plain.graphemes(true).map(UnicodeWidthStr::width).sum()
}

/// Verifies every line of `output` fits within `terminal_width` visible terminal columns.
pub fn assert_lines_fit_width(output: &str, terminal_width: usize) -> Result<(), String> {
    for (idx, line) in output.lines().enumerate() {
        let width = display_width(line);
        if width > terminal_width {
            return Err(format!(
                "line {} exceeds terminal_width ({} > {}): {:?}",
                idx + 1,
                width,
                terminal_width,
                strip_ansi(line)
            ));
        }
    }
    Ok(())
}

/// Verifies `--title` output is single-line plain text with zero ANSI or control sequences.
pub fn assert_plain_text_title(output: &str) -> Result<(), String> {
    let trimmed = output
        .strip_suffix("\r\n")
        .or_else(|| output.strip_suffix('\n'))
        .unwrap_or(output);

    if trimmed.contains('\n') || trimmed.contains('\r') {
        return Err(format!(
            "title output must be a single line without embedded newlines: {output:?}"
        ));
    }

    if trimmed.contains('\x1b') {
        return Err(format!(
            "title output must not contain ANSI escape sequences: {output:?}"
        ));
    }

    if let Some(ctrl) = trimmed.chars().find(|ch| ch.is_control()) {
        return Err(format!(
            "title output must not contain control character {ctrl:?}: {output:?}"
        ));
    }

    Ok(())
}

/// Verifies `output` contains zero alternate-screen, mouse-capture, or terminal-query escape
/// sequences, while permitting normal SGR (`\x1b[...m`) and OSC 8 (`\x1b]8;...`) sequences.
pub fn assert_no_terminal_control_sequences(output: &str) -> Result<(), String> {
    let bytes = output.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] != 0x1b {
            i += 1;
            continue;
        }

        let Some(&next) = bytes.get(i + 1) else {
            return Err(format!("trailing bare ESC byte in output: {output:?}"));
        };

        match next {
            b'[' => {
                let mut j = i + 2;
                while j < bytes.len() && !(0x40..=0x7e).contains(&bytes[j]) {
                    j += 1;
                }
                if j >= bytes.len() {
                    return Err(format!(
                        "unterminated CSI sequence in output starting at byte {i}: {output:?}"
                    ));
                }
                let final_byte = bytes[j];
                let params = &bytes[i + 2..j];
                let is_sgr = final_byte == b'm'
                    && params
                        .iter()
                        .all(|b| b.is_ascii_digit() || *b == b';' || *b == b':');
                if !is_sgr {
                    let seq = String::from_utf8_lossy(&bytes[i..=j]);
                    return Err(format!(
                        "forbidden terminal-control CSI sequence {seq:?} in output: {output:?}"
                    ));
                }
                i = j + 1;
            }
            b']' => {
                let end = skip_until_bel_or_st(bytes, i + 2, true);
                let is_osc8 = bytes.get(i + 2..i + 4) == Some(b"8;");
                if !is_osc8 {
                    let seq = String::from_utf8_lossy(&bytes[i..end]);
                    return Err(format!(
                        "forbidden terminal-control OSC sequence {seq:?} in output: {output:?}"
                    ));
                }
                i = end;
            }
            _ => {
                let end = skip_escape_sequence(bytes, i);
                let seq = String::from_utf8_lossy(&bytes[i..end]);
                return Err(format!(
                    "forbidden terminal-control escape sequence {seq:?} in output: {output:?}"
                ));
            }
        }
    }

    Ok(())
}

/// Compares `actual` against `snapshot_path` or writes it when `UPDATE_SNAPSHOTS=1`.
pub fn assert_golden(snapshot_path: impl AsRef<Path>, actual: &str) {
    let update = std::env::var_os("UPDATE_SNAPSHOTS").as_deref() == Some(std::ffi::OsStr::new("1"));
    assert_golden_with_update(snapshot_path, actual, update);
}

/// Compares `actual` against `snapshot_path` or writes it when `update` is `true`.
pub fn assert_golden_with_update(snapshot_path: impl AsRef<Path>, actual: &str, update: bool) {
    if let Err(err) = check_golden_with_update(snapshot_path, actual, update) {
        panic!("{err}");
    }
}

/// Non-panicking golden snapshot verification helper suitable for negative self-tests.
pub fn check_golden_with_update(
    snapshot_path: impl AsRef<Path>,
    actual: &str,
    update: bool,
) -> Result<(), String> {
    let path = snapshot_path.as_ref();
    let normalized_actual = actual.replace("\r\n", "\n");

    if update {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("failed to create snapshot directory {parent:?}: {err}"))?;
        }
        fs::write(path, &normalized_actual)
            .map_err(|err| format!("failed to write golden snapshot {path:?}: {err}"))?;
        return Ok(());
    }

    let expected_raw = fs::read_to_string(path).map_err(|err| {
        format!(
            "missing golden snapshot {path:?} ({err}). Re-run with UPDATE_SNAPSHOTS=1 to create it."
        )
    })?;
    let expected = expected_raw.replace("\r\n", "\n");

    if expected != normalized_actual {
        let mut msg = format!("golden snapshot mismatch for {path:?}\n");
        let _ = writeln!(msg, "--- expected ({} bytes)", expected.len());
        let _ = writeln!(msg, "{expected:?}");
        let _ = writeln!(msg, "+++ actual ({} bytes)", normalized_actual.len());
        let _ = writeln!(msg, "{normalized_actual:?}");
        let _ = write!(
            msg,
            "Hint: re-run with UPDATE_SNAPSHOTS=1 if this change is intentional."
        );
        return Err(msg);
    }

    Ok(())
}

/// Creates a headless Ratatui terminal backed by `TestBackend` at the given dimensions.
#[must_use]
pub fn create_test_terminal(width: u16, height: u16) -> Terminal<TestBackend> {
    let backend = TestBackend::new(width, height);
    Terminal::new(backend).expect("TestBackend terminal initialization must not fail")
}

/// Extracts rendered rows from a Ratatui `Buffer`, trimming trailing spaces per row.
#[must_use]
pub fn buffer_lines(buffer: &Buffer) -> Vec<String> {
    let area = buffer.area;
    let mut lines = Vec::with_capacity(usize::from(area.height));

    for y in area.top()..area.bottom() {
        let mut row = String::with_capacity(usize::from(area.width));
        let mut x = area.left();
        while x < area.right() {
            let cell = &buffer[(x, y)];
            let symbol = cell.symbol();
            row.push_str(symbol);
            let step = symbol.width().max(1);
            x = x.saturating_add(u16::try_from(step).unwrap_or(1));
        }
        lines.push(row.trim_end().to_string());
    }

    lines
}

/// Joins `buffer_lines(buffer)` with `\n` for full-frame text assertions.
#[must_use]
pub fn buffer_text(buffer: &Buffer) -> String {
    buffer_lines(buffer).join("\n")
}
