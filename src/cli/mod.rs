//! CLI mode routing, argument parsing, and zero-crash piped execution guard (Wave 7).
//!
//! Piped execution paths (`statusLine` and `--title`) MUST NEVER initialize interactive
//! terminal modes, alternate screens, or mouse capture.

pub mod host_cmd;
pub mod piped;
pub mod transfer_cmd;

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io::{self, IsTerminal, Read, Write};
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use clap::error::ErrorKind;
use clap::{Parser, Subcommand};

use crate::config::{PathResolutionError, resolve_config_path_with_env};
use crate::host::{CommandEnv, HostPathError, resolve_host_settings_path_with_env};
use crate::ingest::resolve_cache_dir_with_env;
use crate::render::{ColorEnv, RenderOptions};

use self::host_cmd::{InstallArgs, UninstallArgs};
use self::piped::{DEFAULT_PIPED_DEADLINE, PipedMode, run_piped_borrowed, run_piped_owned};
use self::transfer_cmd::{ExportArgs, ImportArgs};

const PROCESS_ENV_KEYS: [&str; 15] = [
    "AGY_STATUSLINE_CONFIG",
    "AGY_SETTINGS_PATH",
    "XDG_CONFIG_HOME",
    "HOME",
    "APPDATA",
    "USERPROFILE",
    "AGY_STATUSLINE_CACHE_DIR",
    "XDG_CACHE_HOME",
    "LOCALAPPDATA",
    "TMPDIR",
    "NO_COLOR",
    "COLORTERM",
    "TERM",
    "COLUMNS",
    "PATH",
];

/// Command-line arguments for `agy-statusline`.
#[derive(Debug, Clone, PartialEq, Eq, Parser)]
#[command(
    name = "agy-statusline",
    version,
    about = "Customizable status line and interactive workbench TUI for Antigravity CLI"
)]
pub struct Cli {
    /// Path to an explicit agy-statusline settings.json file.
    #[arg(long, value_name = "PATH", global = true)]
    pub config: Option<PathBuf>,

    /// Render a single-line plain-text window title from piped stdin JSON.
    #[arg(long)]
    pub title: bool,

    /// Optional utility subcommand (takes precedence over stdin TTY detection).
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Non-interactive utility subcommands exposed by `agy-statusline`.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// Install or update `agy-statusline` hooks in Antigravity CLI's `settings.json`.
    Install(InstallArgs),
    /// Uninstall `agy-statusline` hooks (or restore displaced external hooks) from `settings.json`.
    Uninstall(UninstallArgs),
    /// Export the active configuration as portable versioned JSON.
    Export(ExportArgs),
    /// Import configuration JSON from a file or `stdin` (`-`).
    Import(ImportArgs),
}

/// Injectable runtime environment snapshot for deterministic CLI routing and piped execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliEnv {
    /// Whether `stdin` is connected to an interactive terminal.
    pub stdin_is_terminal: bool,
    /// Whether `stdout` is connected to an interactive terminal.
    pub stdout_is_terminal: bool,
    /// Snapshot of process environment variables relevant to config, cache, color, and layout.
    pub env_vars: BTreeMap<String, OsString>,
    /// Platform flag controlling Windows vs Unix path resolution.
    pub is_windows: bool,
    /// Hard wall-clock deadline enforced across piped `statusLine` and `--title` execution.
    pub piped_deadline: Duration,
    /// Optional explicit cache root directory override.
    pub cache_dir_override: Option<PathBuf>,
    /// Optional injectable UTC Unix epoch timestamp in milliseconds.
    pub now_epoch_ms: Option<u64>,
    /// Optional path to the current `agy-statusline` executable.
    pub current_exe: Option<PathBuf>,
}

impl Default for CliEnv {
    fn default() -> Self {
        Self {
            stdin_is_terminal: false,
            stdout_is_terminal: false,
            env_vars: BTreeMap::new(),
            is_windows: cfg!(windows),
            piped_deadline: DEFAULT_PIPED_DEADLINE,
            cache_dir_override: None,
            now_epoch_ms: None,
            current_exe: None,
        }
    }
}

impl CliEnv {
    /// Captures TTY flags, current executable path, and relevant environment variables from the
    /// current process.
    #[must_use]
    pub fn from_process() -> Self {
        let mut env_vars = BTreeMap::new();
        for key in PROCESS_ENV_KEYS {
            if let Some(value) = std::env::var_os(key) {
                env_vars.insert(key.to_owned(), value);
            }
        }

        Self {
            stdin_is_terminal: io::stdin().is_terminal(),
            stdout_is_terminal: io::stdout().is_terminal(),
            env_vars,
            is_windows: cfg!(windows),
            piped_deadline: DEFAULT_PIPED_DEADLINE,
            cache_dir_override: None,
            now_epoch_ms: None,
            current_exe: std::env::current_exe().ok(),
        }
    }

    /// Sets the injected `stdin` and `stdout` terminal flags.
    #[must_use]
    pub const fn with_tty(mut self, stdin_is_terminal: bool, stdout_is_terminal: bool) -> Self {
        self.stdin_is_terminal = stdin_is_terminal;
        self.stdout_is_terminal = stdout_is_terminal;
        self
    }

    /// Inserts or overrides an environment variable in this snapshot.
    #[must_use]
    pub fn with_var(mut self, key: impl Into<String>, value: impl Into<OsString>) -> Self {
        self.env_vars.insert(key.into(), value.into());
        self
    }

    /// Overrides the piped execution wall-clock deadline.
    #[must_use]
    pub const fn with_piped_deadline(mut self, deadline: Duration) -> Self {
        self.piped_deadline = deadline;
        self
    }

    /// Sets an explicit cache directory override.
    #[must_use]
    pub fn with_cache_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.cache_dir_override = Some(dir.into());
        self
    }

    /// Sets an injectable UTC Unix epoch millisecond timestamp.
    #[must_use]
    pub const fn with_now_epoch_ms(mut self, now_epoch_ms: u64) -> Self {
        self.now_epoch_ms = Some(now_epoch_ms);
        self
    }

    /// Sets an injectable path for the current `agy-statusline` executable.
    #[must_use]
    pub fn with_current_exe(mut self, exe: impl Into<PathBuf>) -> Self {
        self.current_exe = Some(exe.into());
        self
    }

    /// Looks up a raw environment variable value from this snapshot.
    #[must_use]
    pub fn get_env(&self, key: &str) -> Option<&OsStr> {
        self.env_vars.get(key).map(OsString::as_os_str)
    }

    /// Looks up a cloned `OsString` environment variable value from this snapshot.
    #[must_use]
    pub fn get_env_os(&self, key: &str) -> Option<OsString> {
        self.env_vars.get(key).cloned()
    }

    /// Looks up a UTF-8 environment variable value from this snapshot.
    #[must_use]
    pub fn get_env_string(&self, key: &str) -> Option<String> {
        self.get_env(key).and_then(OsStr::to_str).map(str::to_owned)
    }

    fn non_blank_env_string(&self, key: &str) -> Option<String> {
        self.get_env_string(key)
            .filter(|value| !value.trim().is_empty())
    }

    /// Resolves the `settings.json` configuration path using this environment snapshot.
    ///
    /// # Errors
    ///
    /// Propagates [`PathResolutionError`] if an explicit override is blank or required platform
    /// home/AppData variables are absent.
    pub fn resolve_config_path(
        &self,
        cli_override: Option<&Path>,
    ) -> Result<PathBuf, PathResolutionError> {
        resolve_config_path_with_env(cli_override, |key| self.get_env_os(key), self.is_windows)
    }

    /// Resolves Antigravity CLI's `settings.json` path using this environment snapshot.
    ///
    /// # Errors
    ///
    /// Propagates [`HostPathError`] if an explicit override is blank or required platform
    /// home/UserProfile variables are absent.
    pub fn resolve_host_settings_path(
        &self,
        explicit_override: Option<&Path>,
    ) -> Result<PathBuf, HostPathError> {
        resolve_host_settings_path_with_env(
            explicit_override,
            |key| self.get_env_os(key),
            self.is_windows,
        )
    }

    /// Builds Wave 4 [`CommandEnv`] from this environment snapshot without reading process globals.
    #[must_use]
    pub fn to_command_env(&self) -> CommandEnv {
        CommandEnv {
            path_env: self.get_env_os("PATH"),
            current_exe: self.current_exe.clone(),
            is_windows: self.is_windows,
        }
    }

    /// Resolves the cache root directory using `cache_dir_override` or this environment snapshot.
    #[must_use]
    pub fn resolve_cache_dir(&self) -> PathBuf {
        if let Some(dir) = &self.cache_dir_override {
            return dir.clone();
        }
        resolve_cache_dir_with_env(|key| self.get_env_os(key), self.is_windows)
    }

    /// Builds injectable [`RenderOptions`] from this environment snapshot without reading process globals.
    #[must_use]
    pub fn to_render_options(&self) -> RenderOptions {
        let home_dir = self
            .non_blank_env_string("HOME")
            .or_else(|| self.non_blank_env_string("USERPROFILE"));

        RenderOptions {
            terminal_width_override: None,
            color_level_override: None,
            color_env: Some(ColorEnv {
                no_color: self.get_env_string("NO_COLOR"),
                colorterm: self.get_env_string("COLORTERM"),
                term: self.get_env_string("TERM"),
            }),
            home_dir,
            columns_env: self.get_env_string("COLUMNS"),
        }
    }
}

/// Resolved execution mode for an invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionMode {
    /// Explicit utility subcommand invocation.
    Subcommand,
    /// Piped multi-line ANSI `statusLine` render mode.
    PipedStatusLine,
    /// Piped single-line plain-text `--title` render mode.
    PipedTitle,
    /// Interactive Live Workbench TUI mode (strictly isolated in `crate::tui`).
    InteractiveTui,
    /// Interactive TUI requested on a TTY `stdin`, but `stdout` is redirected/non-TTY.
    InteractiveTuiRequiresTtyStdout,
}

/// Resolves the execution mode with explicit subcommand precedence over TTY and flag checks.
///
/// Precedence:
/// 1. Explicit subcommand (`Subcommand`)
/// 2. `--title` (`PipedTitle`)
/// 3. Non-TTY `stdin` (`PipedStatusLine`)
/// 4. TTY `stdin` + TTY `stdout` (`InteractiveTui`)
/// 5. TTY `stdin` + non-TTY `stdout` (`InteractiveTuiRequiresTtyStdout`)
#[must_use]
pub const fn resolve_mode_with_subcommand(
    has_subcommand: bool,
    title: bool,
    stdin_is_terminal: bool,
    stdout_is_terminal: bool,
) -> ExecutionMode {
    if has_subcommand {
        ExecutionMode::Subcommand
    } else if title {
        ExecutionMode::PipedTitle
    } else if !stdin_is_terminal {
        ExecutionMode::PipedStatusLine
    } else if stdout_is_terminal {
        ExecutionMode::InteractiveTui
    } else {
        ExecutionMode::InteractiveTuiRequiresTtyStdout
    }
}

/// Resolves the execution mode from parsed [`Cli`] flags and `stdin`/`stdout` TTY states.
#[must_use]
pub const fn resolve_mode(
    cli: &Cli,
    stdin_is_terminal: bool,
    stdout_is_terminal: bool,
) -> ExecutionMode {
    resolve_mode_with_subcommand(
        cli.command.is_some(),
        cli.title,
        stdin_is_terminal,
        stdout_is_terminal,
    )
}

/// Executes `f` inside a `std::panic::catch_unwind` boundary, returning `ExitCode::SUCCESS`
/// if an unexpected panic unwinds.
///
/// Requires `panic = "unwind"` (preserved in `[profile.release]`) so piped invocations
/// never trip Antigravity CLI's 30-consecutive-failure circuit breaker.
pub fn run_guarded<F>(f: F) -> ExitCode
where
    F: FnOnce() -> ExitCode,
{
    panic::catch_unwind(AssertUnwindSafe(f)).unwrap_or(ExitCode::SUCCESS)
}

/// Top-level binary entrypoint wrapped in a panic-safe unwind boundary for piped invocations.
pub fn run_with_panic_guard() -> ExitCode {
    let env = CliEnv::from_process();
    let args: Vec<OsString> = std::env::args_os().collect();
    let has_subcommand = args_have_known_subcommand(&args);
    let is_piped_invocation =
        !has_subcommand && (!env.stdin_is_terminal || args.iter().any(|arg| arg == "--title"));

    if is_piped_invocation {
        panic::set_hook(Box::new(|_| {}));
        return run_guarded(|| {
            let mut stdout = io::stdout().lock();
            let mut stderr = io::stderr().lock();
            run_with_owned_stdin(&args, &env, io::stdin(), &mut stdout, &mut stderr)
        });
    }

    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    run_with_owned_stdin(&args, &env, io::stdin(), &mut stdout, &mut stderr)
}

/// Testable CLI execution entrypoint operating on injected arguments and I/O streams.
pub fn run_with_io<I, T, R, W, E>(
    args: I,
    stdin_is_terminal: bool,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
    R: Read,
    W: Write,
    E: Write,
{
    let env = CliEnv::from_process().with_tty(stdin_is_terminal, stdin_is_terminal);
    run_with_env(args, &env, stdin, stdout, stderr)
}

/// Testable CLI execution entrypoint operating on injected arguments, [`CliEnv`], and borrowed I/O streams.
pub fn run_with_env<I, T, R, W, E>(
    args: I,
    env: &CliEnv,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
    R: Read,
    W: Write,
    E: Write,
{
    let (cli, mode) = match parse_and_route_cli(args, env, stdout, stderr) {
        Ok(routed) => routed,
        Err(code) => return code,
    };

    match mode {
        ExecutionMode::PipedStatusLine => run_piped_borrowed(
            PipedMode::StatusLine,
            cli.config.as_deref(),
            env,
            stdin,
            stdout,
        ),
        ExecutionMode::PipedTitle => {
            run_piped_borrowed(PipedMode::Title, cli.config.as_deref(), env, stdin, stdout)
        }
        ExecutionMode::Subcommand => {
            let Some(command) = cli.command else {
                return ExitCode::from(2);
            };
            dispatch_subcommand(command, cli.config.as_deref(), env, stdin, stdout, stderr)
        }
        other => dispatch_non_piped(other, stderr),
    }
}

fn run_with_owned_stdin<I, T, R, W, E>(
    args: I,
    env: &CliEnv,
    stdin: R,
    stdout: &mut W,
    stderr: &mut E,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
    R: Read + Send + 'static,
    W: Write,
    E: Write,
{
    let (cli, mode) = match parse_and_route_cli(args, env, stdout, stderr) {
        Ok(routed) => routed,
        Err(code) => return code,
    };

    match mode {
        ExecutionMode::PipedStatusLine => run_piped_owned(
            PipedMode::StatusLine,
            cli.config.as_deref(),
            env,
            stdin,
            stdout,
        ),
        ExecutionMode::PipedTitle => {
            run_piped_owned(PipedMode::Title, cli.config.as_deref(), env, stdin, stdout)
        }
        ExecutionMode::Subcommand => {
            let Some(command) = cli.command else {
                return ExitCode::from(2);
            };
            let mut stdin_handle = stdin;
            dispatch_subcommand(
                command,
                cli.config.as_deref(),
                env,
                &mut stdin_handle,
                stdout,
                stderr,
            )
        }
        other => dispatch_non_piped(other, stderr),
    }
}

fn dispatch_subcommand<R: Read, W: Write, E: Write>(
    command: Command,
    cli_config: Option<&Path>,
    env: &CliEnv,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> ExitCode {
    match command {
        Command::Install(args) => host_cmd::run_install(&args, cli_config, env, stdout, stderr),
        Command::Uninstall(args) => host_cmd::run_uninstall(&args, cli_config, env, stdout, stderr),
        Command::Export(args) => transfer_cmd::run_export(&args, cli_config, env, stdout, stderr),
        Command::Import(args) => {
            transfer_cmd::run_import(&args, cli_config, env, stdin, stdout, stderr)
        }
    }
}

fn args_have_known_subcommand(args: &[OsString]) -> bool {
    let mut iter = args.iter().skip(1);
    while let Some(arg) = iter.next() {
        let Some(s) = arg.to_str() else {
            return false;
        };
        if s == "--" {
            return false;
        }
        if s == "--config" {
            let _ = iter.next();
            continue;
        }
        if s.starts_with("--config=") || s == "--title" {
            continue;
        }
        if s.starts_with('-') {
            continue;
        }
        return matches!(s, "install" | "uninstall" | "export" | "import");
    }
    false
}

fn parse_and_route_cli<I, T, W, E>(
    args: I,
    env: &CliEnv,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<(Cli, ExecutionMode), ExitCode>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
    W: Write,
    E: Write,
{
    let args_vec: Vec<OsString> = args.into_iter().map(Into::into).collect();
    let has_known_subcommand = args_have_known_subcommand(&args_vec);

    let cli = match Cli::try_parse_from(&args_vec) {
        Ok(cli) => cli,
        Err(err) => {
            return Err(match err.kind() {
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
                    let _ = write!(stdout, "{err}");
                    ExitCode::SUCCESS
                }
                _ => {
                    if !env.stdin_is_terminal && !has_known_subcommand {
                        // In piped mode, avoid tripping the host circuit breaker.
                        ExitCode::SUCCESS
                    } else {
                        let _ = write!(stderr, "{err}");
                        ExitCode::from(2)
                    }
                }
            });
        }
    };

    let mode = resolve_mode(&cli, env.stdin_is_terminal, env.stdout_is_terminal);
    Ok((cli, mode))
}

fn dispatch_non_piped<E: Write>(mode: ExecutionMode, stderr: &mut E) -> ExitCode {
    match mode {
        ExecutionMode::InteractiveTui => {
            if let Err(err) = crate::tui::run_workbench() {
                let _ = writeln!(stderr, "error: failed to launch interactive TUI: {err}");
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        ExecutionMode::InteractiveTuiRequiresTtyStdout => {
            let _ = writeln!(
                stderr,
                "error: interactive TUI mode requires stdout to be a terminal; pipe JSON on stdin or use --title"
            );
            ExitCode::from(2)
        }
        ExecutionMode::Subcommand => ExitCode::from(2),
        ExecutionMode::PipedStatusLine | ExecutionMode::PipedTitle => ExitCode::SUCCESS,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Cursor;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static CLI_TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_dir(label: &str) -> PathBuf {
        let id = CLI_TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy-statusline-cli-test-{label}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create cli test dir");
        dir
    }

    #[test]
    fn resolves_all_mode_tty_and_subcommand_precedence_combinations() {
        for title in [false, true] {
            for stdin_tty in [false, true] {
                for stdout_tty in [false, true] {
                    assert_eq!(
                        resolve_mode_with_subcommand(true, title, stdin_tty, stdout_tty),
                        ExecutionMode::Subcommand,
                        "subcommand must win for title={title}, stdin_tty={stdin_tty}, stdout_tty={stdout_tty}"
                    );
                }
            }
        }

        for stdin_tty in [false, true] {
            for stdout_tty in [false, true] {
                assert_eq!(
                    resolve_mode_with_subcommand(false, true, stdin_tty, stdout_tty),
                    ExecutionMode::PipedTitle
                );
            }
        }

        for stdout_tty in [false, true] {
            assert_eq!(
                resolve_mode_with_subcommand(false, false, false, stdout_tty),
                ExecutionMode::PipedStatusLine
            );
        }

        assert_eq!(
            resolve_mode_with_subcommand(false, false, true, true),
            ExecutionMode::InteractiveTui
        );
        assert_eq!(
            resolve_mode_with_subcommand(false, false, true, false),
            ExecutionMode::InteractiveTuiRequiresTtyStdout
        );

        let default_cli = Cli {
            config: None,
            title: false,
            command: None,
        };
        let title_cli = Cli {
            config: Some(PathBuf::from("/tmp/custom.json")),
            title: true,
            command: None,
        };
        let subcommand_cli = Cli {
            config: None,
            title: false,
            command: Some(Command::Export(ExportArgs { output: None })),
        };
        assert_eq!(
            resolve_mode(&default_cli, false, false),
            ExecutionMode::PipedStatusLine
        );
        assert_eq!(
            resolve_mode(&default_cli, true, true),
            ExecutionMode::InteractiveTui
        );
        assert_eq!(
            resolve_mode(&default_cli, true, false),
            ExecutionMode::InteractiveTuiRequiresTtyStdout
        );
        assert_eq!(
            resolve_mode(&title_cli, true, false),
            ExecutionMode::PipedTitle
        );
        assert_eq!(
            resolve_mode(&subcommand_cli, false, false),
            ExecutionMode::Subcommand
        );
        assert_eq!(
            resolve_mode(&subcommand_cli, true, false),
            ExecutionMode::Subcommand
        );
    }

    #[test]
    fn parses_global_config_flag_across_modes() {
        let cli = Cli::try_parse_from(["agy-statusline", "--config", "/tmp/cfg.json", "--title"])
            .expect("parse --config and --title");
        assert_eq!(cli.config.as_deref(), Some(Path::new("/tmp/cfg.json")));
        assert!(cli.title);
    }

    #[test]
    fn version_and_help_flags_exit_zero_with_stdout() {
        for flag in ["--version", "--help"] {
            let mut stdin = io::empty();
            let mut stdout = Vec::new();
            let mut stderr = Vec::new();

            let code = run_with_io(
                ["agy-statusline", flag],
                true,
                &mut stdin,
                &mut stdout,
                &mut stderr,
            );

            assert_eq!(code, ExitCode::SUCCESS);
            let out = String::from_utf8(stdout).expect("output must be valid UTF-8");
            assert!(out.contains("agy-statusline"));
            if flag == "--version" {
                assert!(out.contains(env!("CARGO_PKG_VERSION")));
            } else {
                assert!(out.contains("--config"));
                assert!(out.contains("--title"));
            }
            assert!(stderr.is_empty());
        }
    }

    #[test]
    fn tty_stdin_with_non_tty_stdout_writes_stderr_and_exits_two() {
        let env = CliEnv::default().with_tty(true, false);
        let mut stdin = io::empty();
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();

        let code = run_with_env(
            ["agy-statusline"],
            &env,
            &mut stdin,
            &mut stdout,
            &mut stderr,
        );

        assert_eq!(code, ExitCode::from(2));
        assert!(stdout.is_empty());
        let err = String::from_utf8(stderr).expect("stderr utf8");
        assert!(err.contains("requires stdout to be a terminal"));
    }

    #[test]
    fn tty_stdin_with_tty_stdout_launches_interactive_tui_cleanly() {
        let env = CliEnv::default().with_tty(true, true);
        let mut stdin = io::empty();
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();

        let code = run_with_env(
            ["agy-statusline"],
            &env,
            &mut stdin,
            &mut stdout,
            &mut stderr,
        );

        assert_eq!(code, ExitCode::SUCCESS);
        assert!(stderr.is_empty());
    }

    #[test]
    fn invalid_cli_flags_exit_zero_when_piped_and_exit_two_when_tty() {
        let piped_env = CliEnv::default().with_tty(false, false);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let piped_code = run_with_env(
            ["agy-statusline", "--unknown-flag"],
            &piped_env,
            &mut Cursor::new(b"{}"),
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(piped_code, ExitCode::SUCCESS);
        assert!(stdout.is_empty());
        assert!(stderr.is_empty());

        let tty_env = CliEnv::default().with_tty(true, true);
        let mut tty_stdout = Vec::new();
        let mut tty_stderr = Vec::new();
        let tty_code = run_with_env(
            ["agy-statusline", "--unknown-flag"],
            &tty_env,
            &mut io::empty(),
            &mut tty_stdout,
            &mut tty_stderr,
        );
        assert_eq!(tty_code, ExitCode::from(2));
        assert!(!tty_stderr.is_empty());
    }

    #[test]
    fn malformed_and_non_utf8_piped_inputs_exit_zero_via_run_with_env() {
        let dir = unique_temp_dir("malformed");
        let env = CliEnv::default()
            .with_tty(false, false)
            .with_cache_dir(dir.join("cache"))
            .with_var("HOME", dir.as_os_str())
            .with_var("COLORTERM", "truecolor")
            .with_var("TERM", "xterm-256color")
            .with_now_epoch_ms(1_700_000_000_000);

        let inputs: [&[u8]; 3] = [b"", b"{not-json", &[0xff, 0xfe, 0x00, 0x80]];
        for payload in inputs {
            let mut status_out = Vec::new();
            let mut status_err = Vec::new();
            let status_code = run_with_env(
                ["agy-statusline"],
                &env,
                &mut Cursor::new(payload),
                &mut status_out,
                &mut status_err,
            );
            assert_eq!(status_code, ExitCode::SUCCESS);
            assert!(status_err.is_empty());

            let mut title_out = Vec::new();
            let mut title_err = Vec::new();
            let title_code = run_with_env(
                ["agy-statusline", "--title"],
                &env,
                &mut Cursor::new(payload),
                &mut title_out,
                &mut title_err,
            );
            assert_eq!(title_code, ExitCode::SUCCESS);
            assert!(title_err.is_empty());
            assert!(!String::from_utf8_lossy(&title_out).contains('\x1b'));
        }
    }

    #[test]
    fn run_guarded_catches_panic_and_exits_zero() {
        let code = run_guarded(|| {
            panic!("simulated unexpected piped panic");
        });

        assert_eq!(code, ExitCode::SUCCESS);
    }

    #[test]
    fn run_piped_owned_recovers_from_reader_panic_and_exits_zero() {
        struct PanickingReader;
        impl Read for PanickingReader {
            fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
                panic!("simulated worker thread panic");
            }
        }

        let env = CliEnv::default().with_tty(false, false);
        let mut stdout = Vec::new();
        let code = run_piped_owned(
            PipedMode::StatusLine,
            None,
            &env,
            PanickingReader,
            &mut stdout,
        );
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(stdout.is_empty());
    }

    #[test]
    fn subcommand_detection_skips_global_flags_and_exits_two_on_invalid_flags_under_non_tty_stdin()
    {
        assert!(args_have_known_subcommand(&[
            OsString::from("agy-statusline"),
            OsString::from("install"),
            OsString::from("--bad"),
        ]));
        assert!(args_have_known_subcommand(&[
            OsString::from("agy-statusline"),
            OsString::from("--config"),
            OsString::from("/tmp/foo.json"),
            OsString::from("install"),
            OsString::from("--bad"),
        ]));
        assert!(args_have_known_subcommand(&[
            OsString::from("agy-statusline"),
            OsString::from("--config=/tmp/foo.json"),
            OsString::from("export"),
            OsString::from("--unknown"),
        ]));
        assert!(!args_have_known_subcommand(&[
            OsString::from("agy-statusline"),
            OsString::from("--config"),
            OsString::from("install"),
        ]));
        assert!(!args_have_known_subcommand(&[
            OsString::from("agy-statusline"),
            OsString::from("--unknown-piped-flag"),
        ]));

        let piped_env = CliEnv::default().with_tty(false, false);
        for argv in [
            vec!["agy-statusline", "install", "--unknown-flag"],
            vec![
                "agy-statusline",
                "--config",
                "/tmp/cfg.json",
                "uninstall",
                "--unknown-flag",
            ],
            vec![
                "agy-statusline",
                "--config=/tmp/cfg.json",
                "export",
                "--unknown-flag",
            ],
            vec!["agy-statusline", "import"],
        ] {
            let mut stdout = Vec::new();
            let mut stderr = Vec::new();
            let code = run_with_env(
                argv.clone(),
                &piped_env,
                &mut io::empty(),
                &mut stdout,
                &mut stderr,
            );
            assert_eq!(
                code,
                ExitCode::from(2),
                "expected exit 2 for {argv:?}, stderr={}",
                String::from_utf8_lossy(&stderr)
            );
            assert!(stdout.is_empty());
            assert!(!stderr.is_empty());
        }
    }

    #[test]
    fn cli_env_captures_agy_settings_path_and_builds_command_env() {
        let env = CliEnv::default()
            .with_var("AGY_SETTINGS_PATH", "/tmp/agy/settings.json")
            .with_var("PATH", "/usr/local/bin")
            .with_current_exe("/opt/bin/agy-statusline");

        assert_eq!(
            env.resolve_host_settings_path(None).unwrap(),
            PathBuf::from("/tmp/agy/settings.json")
        );
        let cmd_env = env.to_command_env();
        assert_eq!(cmd_env.path_env, Some(OsString::from("/usr/local/bin")));
        assert_eq!(
            cmd_env.current_exe,
            Some(PathBuf::from("/opt/bin/agy-statusline"))
        );
        assert_eq!(cmd_env.is_windows, env.is_windows);
    }
}
