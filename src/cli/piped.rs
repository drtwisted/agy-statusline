//! Live piped `statusLine` and `--title` rendering pipeline with circuit-breaker safeguards.
//!
//! All functions in this module MUST remain strictly isolated from `crate::tui` (no raw mode,
//! alternate screen, mouse capture, or terminal queries) and MUST guarantee `ExitCode::SUCCESS`
//! even under malformed inputs, >1 MiB payloads, config corruption, wall-clock timeouts, or panics.

use std::io::{Read, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::config::{
    BasicColor, ColorSpec, Config, DEGRADED_CONFIG_BADGE, LineConfig, PathResolutionError,
    WidgetInstance, load_config, widget_ids,
};
use crate::ingest::{DEFAULT_GIT_TIMEOUT_MS, IngestOptions, RenderTarget, ingest_from_bytes};
use crate::render::RenderEngine;

use super::CliEnv;

/// Maximum number of bytes accepted from piped `stdin` before safely degrading (1 MiB).
pub const MAX_PIPED_STDIN_BYTES: usize = 1024 * 1024;

/// Hard wall-clock deadline enforced across piped `statusLine` and `--title` execution.
pub const DEFAULT_PIPED_DEADLINE: Duration = Duration::from_millis(1_500);

const GIT_DEADLINE_SAFETY_MARGIN: Duration = Duration::from_millis(50);

/// Piped rendering mode selected by CLI routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipedMode {
    /// Multi-line ANSI `statusLine` output.
    StatusLine,
    /// Single-line plain-text `--title` output.
    Title,
}

impl PipedMode {
    const fn render_target(self) -> RenderTarget {
        match self {
            Self::StatusLine => RenderTarget::StatusLine,
            Self::Title => RenderTarget::Title,
        }
    }
}

/// Outcome of reading piped `stdin` with a hard byte ceiling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StdinReadOutcome {
    /// Input fit within the byte ceiling and was captured completely.
    Bytes(Vec<u8>),
    /// Input exceeded the byte ceiling; reading stopped immediately to bound memory.
    Oversized,
    /// Reading from `stdin` failed with an I/O error.
    IoError,
}

/// Reads from `reader` up to `limit` bytes without allocating beyond `limit + 1` bytes.
pub fn read_bounded_stdin<R: Read>(reader: &mut R, limit: usize) -> StdinReadOutcome {
    let take_limit = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
    let mut buf = Vec::new();
    let mut bounded = reader.take(take_limit);

    match bounded.read_to_end(&mut buf) {
        Ok(_) if buf.len() > limit => StdinReadOutcome::Oversized,
        Ok(_) => StdinReadOutcome::Bytes(buf),
        Err(_) => StdinReadOutcome::IoError,
    }
}

/// Executes piped rendering using an owned `stdin` reader inside a deadline-guarded worker thread.
///
/// If reading `stdin`, loading config, ingesting, or rendering exceeds `env.piped_deadline` (or if
/// the worker thread panics), returns `ExitCode::SUCCESS` immediately without blocking on a wedged
/// OS pipe.
pub fn run_piped_owned<R, W>(
    mode: PipedMode,
    config_override: Option<&Path>,
    env: &CliEnv,
    mut stdin: R,
    stdout: &mut W,
) -> ExitCode
where
    R: Read + Send + 'static,
    W: Write,
{
    let deadline = env.piped_deadline;
    let started_at = Instant::now();
    let config_override = config_override.map(Path::to_path_buf);
    let env_cloned = env.clone();

    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let raw_bytes = match read_bounded_stdin(&mut stdin, MAX_PIPED_STDIN_BYTES) {
            StdinReadOutcome::Bytes(bytes) => bytes,
            StdinReadOutcome::Oversized | StdinReadOutcome::IoError => Vec::new(),
        };
        let output = render_piped_bytes(
            mode,
            config_override.as_deref(),
            &env_cloned,
            &raw_bytes,
            started_at,
        );
        let _ = tx.send(output);
    });

    emit_with_timeout(rx, deadline, stdout)
}

/// Executes piped rendering using a borrowed `stdin` reader, bounding both `stdin` size and
/// downstream execution by `env.piped_deadline`.
pub fn run_piped_borrowed<R, W>(
    mode: PipedMode,
    config_override: Option<&Path>,
    env: &CliEnv,
    stdin: &mut R,
    stdout: &mut W,
) -> ExitCode
where
    R: Read,
    W: Write,
{
    let started_at = Instant::now();
    let raw_bytes = match read_bounded_stdin(stdin, MAX_PIPED_STDIN_BYTES) {
        StdinReadOutcome::Bytes(bytes) => bytes,
        StdinReadOutcome::Oversized | StdinReadOutcome::IoError => Vec::new(),
    };

    let Some(remaining) = env.piped_deadline.checked_sub(started_at.elapsed()) else {
        return ExitCode::SUCCESS;
    };

    let config_override = config_override.map(Path::to_path_buf);
    let env_cloned = env.clone();
    let (tx, rx) = mpsc::channel();

    std::thread::spawn(move || {
        let output = render_piped_bytes(
            mode,
            config_override.as_deref(),
            &env_cloned,
            &raw_bytes,
            started_at,
        );
        let _ = tx.send(output);
    });

    emit_with_timeout(rx, remaining, stdout)
}

fn emit_with_timeout<W: Write>(
    rx: mpsc::Receiver<String>,
    timeout: Duration,
    stdout: &mut W,
) -> ExitCode {
    match rx.recv_timeout(timeout) {
        Ok(output) => {
            if !output.is_empty() {
                let _ = stdout.write_all(output.as_bytes());
                let _ = stdout.flush();
            }
            ExitCode::SUCCESS
        }
        Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => ExitCode::SUCCESS,
    }
}

/// Runs the synchronous Wave 2 -> Wave 3 -> Wave 6 piped render pipeline from raw `stdin` bytes.
pub(crate) fn render_piped_bytes(
    mode: PipedMode,
    config_override: Option<&Path>,
    env: &CliEnv,
    raw_stdin: &[u8],
    started_at: Instant,
) -> String {
    let (mut config, is_degraded) = load_piped_config(config_override, env);

    if mode == PipedMode::StatusLine && is_degraded {
        inject_degraded_badge(&mut config);
    }

    let Some(remaining) = env.piped_deadline.checked_sub(started_at.elapsed()) else {
        return String::new();
    };

    let git_timeout = clamp_git_timeout(remaining);

    let ingest_options = IngestOptions {
        cache_dir: Some(env.resolve_cache_dir()),
        git_timeout,
        now_epoch_ms: env.now_epoch_ms,
        ..IngestOptions::default()
    };

    let ctx = ingest_from_bytes(raw_stdin, &config, mode.render_target(), &ingest_options);
    let render_options = env.to_render_options();
    let engine = RenderEngine::with_builtins();

    match mode {
        PipedMode::StatusLine => {
            let rendered = engine.render_status_line(&config, &ctx, &render_options);
            let mut text = rendered.to_ansi_string();
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text
        }
        PipedMode::Title => {
            let rendered = engine.render_title(&config, &ctx, &render_options);
            let mut text = rendered.text;
            if !text.is_empty() {
                text.push('\n');
            }
            text
        }
    }
}

/// Clamps downstream Git collector timeout to the remaining piped deadline budget.
#[must_use]
pub fn clamp_git_timeout(remaining: Duration) -> Duration {
    Duration::from_millis(DEFAULT_GIT_TIMEOUT_MS)
        .min(remaining.saturating_sub(GIT_DEADLINE_SAFETY_MARGIN))
}

fn load_piped_config(config_override: Option<&Path>, env: &CliEnv) -> (Config, bool) {
    match env.resolve_config_path(config_override) {
        Ok(path) => {
            let loaded = load_config(&path);
            let degraded = loaded.status.is_degraded();
            (loaded.config, degraded)
        }
        Err(PathResolutionError::EmptyCliOverride) => (Config::default(), true),
        Err(PathResolutionError::MissingHomeDir | PathResolutionError::MissingAppDataDir) => {
            (Config::default(), false)
        }
    }
}

pub(crate) fn inject_degraded_badge(config: &mut Config) {
    if config.lines.is_empty() {
        config.lines.push(LineConfig::default());
    }
    config.lines[0]
        .widgets
        .insert(0, degraded_config_badge_widget());
}

fn degraded_config_badge_widget() -> WidgetInstance {
    let mut badge = WidgetInstance::new(widget_ids::CUSTOM_TEXT);
    badge.fg = Some(ColorSpec::Basic(BasicColor::Red));
    badge.bold = Some(true);
    badge.priority = Some(0);
    badge.options.insert(
        "text".to_owned(),
        Value::String(DEGRADED_CONFIG_BADGE.to_owned()),
    );
    badge
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::{self, Cursor};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::thread;

    use super::*;

    static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_dir(label: &str) -> PathBuf {
        let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy-statusline-piped-test-{label}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    fn isolated_env(temp_dir: &Path) -> CliEnv {
        CliEnv::default()
            .with_tty(false, false)
            .with_cache_dir(temp_dir.join("cache"))
            .with_var("HOME", "/Users/dev")
            .with_var("COLORTERM", "truecolor")
            .with_var("TERM", "xterm-256color")
            .with_now_epoch_ms(1_700_000_000_000)
    }

    struct SlowReader {
        delay: Duration,
        payload: Vec<u8>,
        sent: bool,
    }

    impl Read for SlowReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.sent {
                return Ok(0);
            }
            thread::sleep(self.delay);
            self.sent = true;
            let n = self.payload.len().min(buf.len());
            buf[..n].copy_from_slice(&self.payload[..n]);
            Ok(n)
        }
    }

    #[test]
    fn read_bounded_stdin_enforces_exact_byte_cap() {
        let exact = vec![b'a'; 16];
        let mut exact_cursor = Cursor::new(exact.clone());
        assert_eq!(
            read_bounded_stdin(&mut exact_cursor, 16),
            StdinReadOutcome::Bytes(exact)
        );

        let oversized = vec![b'a'; 17];
        let mut oversized_cursor = Cursor::new(oversized);
        assert_eq!(
            read_bounded_stdin(&mut oversized_cursor, 16),
            StdinReadOutcome::Oversized
        );

        let mega_oversized = vec![b'{'; MAX_PIPED_STDIN_BYTES + 4096];
        let mut mega_cursor = Cursor::new(mega_oversized);
        assert_eq!(
            read_bounded_stdin(&mut mega_cursor, MAX_PIPED_STDIN_BYTES),
            StdinReadOutcome::Oversized
        );
    }

    #[test]
    fn live_piped_status_line_and_title_render_with_config_override() {
        let dir = unique_temp_dir("config-override");
        let cfg_path = dir.join("custom.json");
        fs::write(
            &cfg_path,
            r#"{
                "schemaVersion": 1,
                "lines": [
                    {
                        "widgets": [
                            { "type": "custom_text", "options": { "text": "CUSTOM" } },
                            { "type": "agent_state" }
                        ]
                    }
                ],
                "title": {
                    "widgets": [
                        { "type": "custom_text", "options": { "text": "MYTITLE" } },
                        { "type": "agent_state" }
                    ],
                    "separator": " | "
                }
            }"#,
        )
        .expect("write custom config");

        let env = isolated_env(&dir);
        let payload = br#"{"agent_state":"WORKING","terminal_width":80}"#;

        let mut status_out = Vec::new();
        let status_code = run_piped_borrowed(
            PipedMode::StatusLine,
            Some(&cfg_path),
            &env,
            &mut Cursor::new(payload.as_slice()),
            &mut status_out,
        );
        assert_eq!(status_code, ExitCode::SUCCESS);
        let status_str = String::from_utf8(status_out).expect("utf8 status output");
        assert!(status_str.contains("CUSTOM"));
        assert!(status_str.contains("WORKING"));
        assert!(!status_str.contains(DEGRADED_CONFIG_BADGE));

        let mut title_out = Vec::new();
        let title_code = run_piped_borrowed(
            PipedMode::Title,
            Some(&cfg_path),
            &env,
            &mut Cursor::new(payload.as_slice()),
            &mut title_out,
        );
        assert_eq!(title_code, ExitCode::SUCCESS);
        let title_str = String::from_utf8(title_out).expect("utf8 title output");
        assert_eq!(title_str, "MYTITLE | > WORKING\n");
        assert!(!title_str.contains('\x1b'));
    }

    #[test]
    fn degraded_config_injects_badge_on_status_line_only_and_preserves_corrupt_file() {
        let dir = unique_temp_dir("degraded");
        let cfg_path = dir.join("corrupt.json");
        let original_corrupt = "{ this is not valid json";
        fs::write(&cfg_path, original_corrupt).expect("write corrupt config");

        let env = isolated_env(&dir);
        let payload = br#"{"agent_state":"WORKING","terminal_width":100}"#;

        let mut status_out = Vec::new();
        let code = run_piped_borrowed(
            PipedMode::StatusLine,
            Some(&cfg_path),
            &env,
            &mut Cursor::new(payload.as_slice()),
            &mut status_out,
        );
        assert_eq!(code, ExitCode::SUCCESS);
        let status_str = String::from_utf8(status_out).expect("utf8");
        let first_line = status_str.lines().next().expect("line 1 present");
        assert!(
            first_line.contains(DEGRADED_CONFIG_BADGE),
            "line 1 must contain [!CFG]: {first_line:?}"
        );
        assert!(first_line.contains("WORKING"));

        // NO_COLOR strips ANSI around [!CFG]
        let no_color_env = env.clone().with_var("NO_COLOR", "1");
        let mut plain_status_out = Vec::new();
        let plain_code = run_piped_borrowed(
            PipedMode::StatusLine,
            Some(&cfg_path),
            &no_color_env,
            &mut Cursor::new(payload.as_slice()),
            &mut plain_status_out,
        );
        assert_eq!(plain_code, ExitCode::SUCCESS);
        let plain_status_str = String::from_utf8(plain_status_out).expect("utf8");
        assert!(
            plain_status_str
                .trim_start()
                .starts_with(DEGRADED_CONFIG_BADGE),
            "plain status line must start with [!CFG]: {plain_status_str:?}"
        );
        assert!(!plain_status_str.contains('\x1b'));

        // --title omits [!CFG]
        let mut title_out = Vec::new();
        let title_code = run_piped_borrowed(
            PipedMode::Title,
            Some(&cfg_path),
            &env,
            &mut Cursor::new(payload.as_slice()),
            &mut title_out,
        );
        assert_eq!(title_code, ExitCode::SUCCESS);
        let title_str = String::from_utf8(title_out).expect("utf8");
        assert!(!title_str.contains(DEGRADED_CONFIG_BADGE));
        assert!(!title_str.contains('\x1b'));

        // Corrupt file on disk must remain untouched
        assert_eq!(
            fs::read_to_string(&cfg_path).expect("read corrupt file back"),
            original_corrupt
        );
    }

    #[test]
    fn degraded_config_badge_respects_narrow_terminal_width() {
        let dir = unique_temp_dir("degraded-narrow");
        let cfg_path = dir.join("corrupt.json");
        fs::write(&cfg_path, "{broken").expect("write corrupt config");

        let env = isolated_env(&dir).with_var("NO_COLOR", "1");
        let payload = br#"{"agent_state":"WORKING","terminal_width":16}"#;

        let mut out = Vec::new();
        let code = run_piped_borrowed(
            PipedMode::StatusLine,
            Some(&cfg_path),
            &env,
            &mut Cursor::new(payload.as_slice()),
            &mut out,
        );
        assert_eq!(code, ExitCode::SUCCESS);
        let text = String::from_utf8(out).expect("utf8");
        let line1 = text.lines().next().expect("line 1");
        assert!(line1.contains(DEGRADED_CONFIG_BADGE));
        assert!(line1.chars().count() <= 16, "exceeded width 16: {line1:?}");
    }

    #[test]
    fn slow_reader_honors_hard_deadline_and_exits_zero() {
        let dir = unique_temp_dir("deadline");
        let env = isolated_env(&dir).with_piped_deadline(Duration::from_millis(60));
        let slow = SlowReader {
            delay: Duration::from_millis(500),
            payload: br#"{"agent_state":"WORKING"}"#.to_vec(),
            sent: false,
        };

        let start = Instant::now();
        let mut out = Vec::new();
        let code = run_piped_owned(PipedMode::StatusLine, None, &env, slow, &mut out);
        let elapsed = start.elapsed();

        assert_eq!(code, ExitCode::SUCCESS);
        assert!(
            out.is_empty(),
            "timed-out run should emit safe empty fallback"
        );
        assert!(
            elapsed < Duration::from_millis(300),
            "deadline was not enforced promptly: {elapsed:?}"
        );
    }

    #[test]
    fn oversized_stdin_degrades_safely_and_exits_zero() {
        let dir = unique_temp_dir("oversized");
        let env = isolated_env(&dir);
        let oversized = vec![b'{'; MAX_PIPED_STDIN_BYTES + 128];

        let mut out = Vec::new();
        let code = run_piped_owned(
            PipedMode::StatusLine,
            None,
            &env,
            Cursor::new(oversized),
            &mut out,
        );
        assert_eq!(code, ExitCode::SUCCESS);
        let rendered = String::from_utf8(out).expect("utf8");
        assert!(!rendered.is_empty());
    }

    #[test]
    fn clamp_git_timeout_respects_remaining_deadline_budget() {
        assert_eq!(
            clamp_git_timeout(Duration::from_millis(1_500)),
            Duration::from_millis(DEFAULT_GIT_TIMEOUT_MS)
        );
        assert_eq!(
            clamp_git_timeout(Duration::from_millis(200)),
            Duration::from_millis(150)
        );
        assert_eq!(clamp_git_timeout(Duration::from_millis(30)), Duration::ZERO);
    }
}
