//! CLI mode routing, argument parsing, and zero-crash piped execution guard (Round 7).
//!
//! Piped execution paths (`statusLine` and `--title`) MUST NEVER initialize interactive
//! terminal modes, alternate screens, or mouse capture.

use std::io::{self, IsTerminal, Read, Write};
use std::panic::{self, AssertUnwindSafe};
use std::process::ExitCode;

use clap::Parser;
use clap::error::ErrorKind;

/// Command-line arguments for `agy-statusline`.
#[derive(Debug, PartialEq, Eq, Parser)]
#[command(
    name = "agy-statusline",
    version,
    about = "Customizable status line and interactive workbench TUI for Antigravity CLI"
)]
pub struct Cli {
    /// Render a single-line plain-text window title from piped stdin JSON.
    #[arg(long)]
    pub title: bool,
}

/// Resolved execution mode for an invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionMode {
    /// Piped multi-line ANSI `statusLine` render mode.
    PipedStatusLine,
    /// Piped single-line plain-text `--title` render mode.
    PipedTitle,
    /// Interactive Live Workbench TUI mode (strictly isolated in `crate::tui`).
    InteractiveTui,
}

/// Resolves the execution mode from parsed CLI flags and whether `stdin` is a TTY.
#[must_use]
pub fn resolve_mode(cli: &Cli, stdin_is_terminal: bool) -> ExecutionMode {
    if cli.title {
        ExecutionMode::PipedTitle
    } else if !stdin_is_terminal {
        ExecutionMode::PipedStatusLine
    } else {
        ExecutionMode::InteractiveTui
    }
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

/// Top-level binary entrypoint wrapped in a panic-safe unwind boundary.
pub fn run_with_panic_guard() -> ExitCode {
    let stdin_is_terminal = io::stdin().is_terminal();
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let is_piped_invocation = !stdin_is_terminal || args.iter().any(|arg| arg == "--title");

    if is_piped_invocation {
        panic::set_hook(Box::new(|_| {}));
    }

    run_guarded(|| {
        let mut stdin = io::stdin().lock();
        let mut stdout = io::stdout().lock();
        let mut stderr = io::stderr().lock();
        run_with_io(
            &args,
            stdin_is_terminal,
            &mut stdin,
            &mut stdout,
            &mut stderr,
        )
    })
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
    T: Into<std::ffi::OsString> + Clone,
    R: Read,
    W: Write,
    E: Write,
{
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(err) => {
            return match err.kind() {
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
                    let _ = write!(stdout, "{err}");
                    ExitCode::SUCCESS
                }
                _ => {
                    if !stdin_is_terminal {
                        // In piped mode, avoid tripping the host circuit breaker.
                        ExitCode::SUCCESS
                    } else {
                        let _ = write!(stderr, "{err}");
                        ExitCode::from(2)
                    }
                }
            };
        }
    };

    match resolve_mode(&cli, stdin_is_terminal) {
        ExecutionMode::PipedStatusLine => run_piped_status_line_stub(stdin, stdout),
        ExecutionMode::PipedTitle => run_piped_title_stub(stdin, stdout),
        ExecutionMode::InteractiveTui => {
            let _ = crate::tui::run_workbench();
            ExitCode::SUCCESS
        }
    }
}

fn drain_stdin_bytes<R: Read>(stdin: &mut R) {
    let mut buffer = Vec::new();
    let _ = stdin.read_to_end(&mut buffer);
}

fn run_piped_status_line_stub<R: Read, W: Write>(stdin: &mut R, _stdout: &mut W) -> ExitCode {
    drain_stdin_bytes(stdin);
    ExitCode::SUCCESS
}

fn run_piped_title_stub<R: Read, W: Write>(stdin: &mut R, _stdout: &mut W) -> ExitCode {
    drain_stdin_bytes(stdin);
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_execution_modes_correctly() {
        let default_cli = Cli { title: false };
        let title_cli = Cli { title: true };

        assert_eq!(
            resolve_mode(&default_cli, false),
            ExecutionMode::PipedStatusLine
        );
        assert_eq!(
            resolve_mode(&default_cli, true),
            ExecutionMode::InteractiveTui
        );
        assert_eq!(resolve_mode(&title_cli, false), ExecutionMode::PipedTitle);
        assert_eq!(resolve_mode(&title_cli, true), ExecutionMode::PipedTitle);
    }

    #[test]
    fn version_flag_prints_package_version_and_exits_zero() {
        let mut stdin = io::empty();
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();

        let code = run_with_io(
            ["agy-statusline", "--version"],
            true,
            &mut stdin,
            &mut stdout,
            &mut stderr,
        );

        assert_eq!(code, ExitCode::SUCCESS);
        let out = String::from_utf8(stdout).expect("version output must be valid UTF-8");
        assert!(out.contains("agy-statusline"));
        assert!(out.contains(env!("CARGO_PKG_VERSION")));
        assert!(stderr.is_empty());
    }

    #[test]
    fn run_guarded_catches_panic_and_exits_zero() {
        let code = run_guarded(|| {
            panic!("simulated unexpected piped panic");
        });

        assert_eq!(code, ExitCode::SUCCESS);
    }
}
