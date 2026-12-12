//! Cross-platform command formatting, shell quoting, and leading-token ownership classification.

use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use super::hooks::HookKind;

const BARE_BINARY_NAME: &str = "agy-statusline";
const WINDOWS_BINARY_NAME: &str = "agy-statusline.exe";

/// Strategy used to format the executable portion of an Antigravity CLI hook command.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum CommandStrategy {
    /// Use bare `agy-statusline` when resolvable on `PATH`; otherwise fall back to the
    /// shell-quoted absolute `current_exe` path.
    #[default]
    Auto,
    /// Always emit bare `agy-statusline` (plus hook/config flags).
    BareName,
    /// Always emit the shell-quoted absolute executable path (plus hook/config flags).
    AbsolutePath(PathBuf),
    /// Pass through a validated non-empty caller-provided command string verbatim.
    Custom(String),
}

/// Options controlling how a hook command string is formatted.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommandFormatOptions {
    /// Resolution strategy for the command executable.
    pub strategy: CommandStrategy,
    /// Optional custom `agy-statusline` configuration file path forwarded via `--config`.
    pub config_path: Option<PathBuf>,
}

/// Injectable environment inputs for deterministic cross-platform command formatting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandEnv {
    /// Raw `PATH` environment variable value.
    pub path_env: Option<OsString>,
    /// Resolved path of the current `agy-statusline` executable.
    pub current_exe: Option<PathBuf>,
    /// Whether commands should be formatted for Windows (`cmd /c`) rather than POSIX (`sh -c`).
    pub is_windows: bool,
}

impl CommandEnv {
    /// Captures `PATH`, `current_exe`, and host OS target from the current process environment.
    #[must_use]
    pub fn from_process() -> Self {
        Self {
            path_env: std::env::var_os("PATH"),
            current_exe: std::env::current_exe().ok(),
            is_windows: cfg!(windows),
        }
    }
}

/// Error returned while validating or formatting an Antigravity CLI hook command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandFormatError {
    /// A `Custom` command string was empty or whitespace-only.
    EmptyCustomCommand,
    /// A provided executable or config path was empty or whitespace-only.
    EmptyPath,
    /// A provided path began with an unexpanded tilde (`~`, `~/...`, or `~\...`).
    UnexpandedTildePath {
        /// Rejecting path containing an unexpanded tilde.
        path: PathBuf,
    },
    /// An `AbsolutePath` or fallback `current_exe` was not an absolute path for the target OS.
    NotAbsolutePath {
        /// Non-absolute path supplied to the formatter.
        path: PathBuf,
    },
    /// `Auto` fell back to `current_exe`, but no current executable path was available.
    MissingCurrentExecutable,
    /// A path could not be represented as valid UTF-8 for `settings.json`.
    NonUtf8Path {
        /// Non-UTF-8 path encountered.
        path: PathBuf,
    },
    /// A command or argument contained unsupported control characters (`\r`, `\n`, or `\0`).
    ControlCharacterInCommand,
}

impl fmt::Display for CommandFormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCustomCommand => {
                f.write_str("custom hook command must not be empty or whitespace-only")
            }
            Self::EmptyPath => f.write_str("command or config path must not be empty"),
            Self::UnexpandedTildePath { path } => write!(
                f,
                "refusing unexpanded tilde path in hook command: {}",
                path.display()
            ),
            Self::NotAbsolutePath { path } => write!(
                f,
                "expected an absolute executable path for hook command, got: {}",
                path.display()
            ),
            Self::MissingCurrentExecutable => f.write_str(
                "agy-statusline is not on PATH and the current executable path could not be determined",
            ),
            Self::NonUtf8Path { path } => {
                write!(f, "path is not valid UTF-8: {}", path.display())
            }
            Self::ControlCharacterInCommand => {
                f.write_str("hook command must not contain newline or NUL control characters")
            }
        }
    }
}

impl std::error::Error for CommandFormatError {}

/// Formats a shell-safe Antigravity CLI hook command for `hook` using `options` and `env`.
///
/// - `Auto`: emits bare `agy-statusline` when resolvable on `env.path_env`, otherwise falls back
///   to the shell-quoted `env.current_exe` absolute path.
/// - `BareName`: emits bare `agy-statusline`.
/// - `AbsolutePath`: emits the shell-quoted absolute path.
/// - `Custom`: validates and returns the trimmed custom command string verbatim.
///
/// For `Auto`, `BareName`, and `AbsolutePath`, appends `--title` when `hook == HookKind::Title`
/// and `--config <quoted-path>` when `options.config_path` is `Some`.
///
/// # Errors
///
/// Returns [`CommandFormatError`] if a custom command is blank, a path is empty/non-UTF-8, an
/// unexpanded `~` path is supplied, an executable path is not absolute, `Auto` has no `PATH`
/// match and no `current_exe`, or an argument contains control characters (`\r`, `\n`, `\0`).
pub fn format_hook_command(
    hook: HookKind,
    options: &CommandFormatOptions,
    env: &CommandEnv,
) -> Result<String, CommandFormatError> {
    if let CommandStrategy::Custom(raw) = &options.strategy {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(CommandFormatError::EmptyCustomCommand);
        }
        if contains_control_chars(trimmed) {
            return Err(CommandFormatError::ControlCharacterInCommand);
        }
        if let Some(cfg) = &options.config_path {
            let _ = validate_non_tilde_utf8_path(cfg)?;
        }
        return Ok(trimmed.to_owned());
    }

    let base = match &options.strategy {
        CommandStrategy::BareName => BARE_BINARY_NAME.to_owned(),
        CommandStrategy::AbsolutePath(path) => format_absolute_exe(path, env.is_windows)?,
        CommandStrategy::Auto => {
            if is_binary_on_path(env) {
                BARE_BINARY_NAME.to_owned()
            } else {
                let exe = env
                    .current_exe
                    .as_deref()
                    .ok_or(CommandFormatError::MissingCurrentExecutable)?;
                format_absolute_exe(exe, env.is_windows)?
            }
        }
        CommandStrategy::Custom(_) => unreachable!("handled above"),
    };

    let mut command = base;
    if hook == HookKind::Title {
        command.push_str(" --title");
    }
    if let Some(config_path) = &options.config_path {
        let cfg_str = validate_non_tilde_utf8_path(config_path)?;
        let quoted_cfg = quote_shell_arg(cfg_str, env.is_windows)?;
        command.push_str(" --config ");
        command.push_str(&quoted_cfg);
    }

    Ok(command)
}

/// Parses the leading executable token from a `sh -c` or `cmd /c` hook command string.
///
/// Trims leading ASCII whitespace and handles single-quoted (`'...'`, including POSIX `'\''`
/// concatenation), double-quoted (`"..."`, handling `\"` and `\\` while preserving Windows path
/// backslashes), and unquoted segments (handling `\ ` space escapes while preserving Windows path
/// backslashes).
///
/// Returns `None` if `command` contains no non-empty leading token.
#[must_use]
pub fn parse_leading_executable_token(command: &str) -> Option<String> {
    let input = command.trim_start_matches(|c: char| c.is_ascii_whitespace());
    if input.is_empty() {
        return None;
    }

    let chars: Vec<char> = input.chars().collect();
    let mut idx = 0;
    let mut token = String::new();
    let mut mode = QuoteMode::Unquoted;

    while idx < chars.len() {
        let ch = chars[idx];
        match mode {
            QuoteMode::Unquoted => {
                if ch.is_ascii_whitespace() {
                    break;
                }
                match ch {
                    '\'' => {
                        mode = QuoteMode::Single;
                        idx += 1;
                    }
                    '"' => {
                        mode = QuoteMode::Double;
                        idx += 1;
                    }
                    '\\' => {
                        if let Some(&next) = chars.get(idx + 1) {
                            if next.is_ascii_whitespace() || matches!(next, '\'' | '"') {
                                token.push(next);
                                idx += 2;
                            } else if next == '\\' {
                                if token.is_empty()
                                    && chars.get(idx + 2).is_some_and(|c| *c != '\\')
                                {
                                    // Preserve UNC prefix `\\server\...`
                                    token.push_str("\\\\");
                                } else {
                                    token.push('\\');
                                }
                                idx += 2;
                            } else {
                                token.push('\\');
                                idx += 1;
                            }
                        } else {
                            token.push('\\');
                            idx += 1;
                        }
                    }
                    _ => {
                        token.push(ch);
                        idx += 1;
                    }
                }
            }
            QuoteMode::Single => {
                if ch == '\'' {
                    mode = QuoteMode::Unquoted;
                } else {
                    token.push(ch);
                }
                idx += 1;
            }
            QuoteMode::Double => {
                if ch == '"' {
                    mode = QuoteMode::Unquoted;
                    idx += 1;
                } else if ch == '\\' {
                    match chars.get(idx + 1).copied() {
                        Some('"') => {
                            token.push('"');
                            idx += 2;
                        }
                        Some('\\') => {
                            if token.is_empty() && chars.get(idx + 2).is_some_and(|c| *c != '\\') {
                                // Preserve Windows UNC prefix `\\server\...` inside quotes.
                                token.push_str("\\\\");
                            } else {
                                token.push('\\');
                            }
                            idx += 2;
                        }
                        _ => {
                            token.push('\\');
                            idx += 1;
                        }
                    }
                } else {
                    token.push(ch);
                    idx += 1;
                }
            }
        }
    }

    (!token.is_empty()).then_some(token)
}

/// Classifies whether `command` invokes `agy-statusline` directly by checking its leading
/// executable token's basename (`agy-statusline` or case-insensitive `agy-statusline.exe`).
///
/// Never uses whole-string substring matching, so wrapper scripts such as
/// `node /home/me/agy-statusline-wrapper.js` classify as `false`.
#[must_use]
pub fn is_agy_statusline_command(command: &str) -> bool {
    let Some(token) = parse_leading_executable_token(command) else {
        return false;
    };

    let basename = token.rsplit(['/', '\\']).next().unwrap_or(token.as_str());
    basename == BARE_BINARY_NAME || basename.eq_ignore_ascii_case(WINDOWS_BINARY_NAME)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuoteMode {
    Unquoted,
    Single,
    Double,
}

fn is_binary_on_path(env: &CommandEnv) -> bool {
    let Some(path_env) = env.path_env.as_deref() else {
        return false;
    };
    let binary_name = if env.is_windows {
        WINDOWS_BINARY_NAME
    } else {
        BARE_BINARY_NAME
    };

    std::env::split_paths(path_env).any(|dir| {
        if dir.as_os_str().is_empty() {
            return false;
        }
        let candidate = dir.join(binary_name);
        is_executable_file(&candidate, env.is_windows)
    })
}

fn is_executable_file(path: &Path, is_windows: bool) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }

    #[cfg(unix)]
    if !is_windows {
        use std::os::unix::fs::PermissionsExt;
        return (meta.permissions().mode() & 0o111) != 0;
    }

    let _ = is_windows;
    true
}

fn format_absolute_exe(path: &Path, is_windows: bool) -> Result<String, CommandFormatError> {
    let path_str = validate_non_tilde_utf8_path(path)?;
    if !is_absolute_for_platform(path_str, is_windows) {
        return Err(CommandFormatError::NotAbsolutePath {
            path: path.to_path_buf(),
        });
    }
    quote_shell_arg(path_str, is_windows)
}

fn validate_non_tilde_utf8_path(path: &Path) -> Result<&str, CommandFormatError> {
    let s = path
        .to_str()
        .ok_or_else(|| CommandFormatError::NonUtf8Path {
            path: path.to_path_buf(),
        })?;
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Err(CommandFormatError::EmptyPath);
    }
    if contains_control_chars(s) {
        return Err(CommandFormatError::ControlCharacterInCommand);
    }
    if trimmed == "~" || trimmed.starts_with("~/") || trimmed.starts_with("~\\") {
        return Err(CommandFormatError::UnexpandedTildePath {
            path: path.to_path_buf(),
        });
    }
    Ok(s)
}

fn is_absolute_for_platform(path: &str, is_windows: bool) -> bool {
    if is_windows {
        let bytes = path.as_bytes();
        let has_drive_prefix = bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'\\' | b'/');
        let is_unc = path.starts_with("\\\\") || path.starts_with("//");
        has_drive_prefix || is_unc
    } else {
        path.starts_with('/')
    }
}

fn contains_control_chars(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '\r' | '\n' | '\0'))
}

fn quote_shell_arg(arg: &str, is_windows: bool) -> Result<String, CommandFormatError> {
    if contains_control_chars(arg) {
        return Err(CommandFormatError::ControlCharacterInCommand);
    }
    if is_windows {
        Ok(quote_windows_arg(arg))
    } else {
        Ok(quote_posix_arg(arg))
    }
}

fn quote_posix_arg(arg: &str) -> String {
    if !arg.is_empty() && arg.bytes().all(is_safe_posix_unquoted_byte) {
        return arg.to_owned();
    }

    let mut out = String::with_capacity(arg.len() + 2);
    out.push('\'');
    for ch in arg.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

fn quote_windows_arg(arg: &str) -> String {
    if !arg.is_empty() && arg.bytes().all(is_safe_windows_unquoted_byte) {
        return arg.to_owned();
    }

    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;
    for ch in arg.chars() {
        match ch {
            '\\' => {
                backslashes += 1;
            }
            '"' => {
                for _ in 0..(backslashes * 2 + 1) {
                    out.push('\\');
                }
                out.push('"');
                backslashes = 0;
            }
            _ => {
                for _ in 0..backslashes {
                    out.push('\\');
                }
                backslashes = 0;
                out.push(ch);
            }
        }
    }
    for _ in 0..(backslashes * 2) {
        out.push('\\');
    }
    out.push('"');
    out
}

const fn is_safe_posix_unquoted_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'_' | b'.' | b'/' | b':' | b'@' | b'%' | b'+' | b'=' | b',' | b'-'
        )
}

const fn is_safe_windows_unquoted_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'/' | b':' | b'\\' | b'-')
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static CMD_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let seq = CMD_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy_statusline_host_cmd_test_{name}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    fn create_test_binary(dir: &Path, name: &str, executable: bool) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, b"#!/bin/sh\n").expect("write test binary");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = if executable { 0o755 } else { 0o644 };
            fs::set_permissions(&path, fs::Permissions::from_mode(mode))
                .expect("set binary permissions");
        }
        let _ = executable;
        path
    }

    #[test]
    fn auto_uses_bare_name_when_on_path_and_forwards_title_and_config() {
        let dir = temp_dir("auto_on_path");
        let _bin = create_test_binary(&dir, "agy-statusline", true);
        let path_env = std::env::join_paths([&dir]).expect("join PATH");

        let env = CommandEnv {
            path_env: Some(path_env),
            current_exe: Some(PathBuf::from("/opt/dev/target/debug/agy-statusline")),
            is_windows: false,
        };

        let status_cmd = format_hook_command(
            HookKind::StatusLine,
            &CommandFormatOptions {
                strategy: CommandStrategy::Auto,
                config_path: None,
            },
            &env,
        )
        .expect("format statusLine command");
        assert_eq!(status_cmd, "agy-statusline");

        let title_cmd = format_hook_command(
            HookKind::Title,
            &CommandFormatOptions {
                strategy: CommandStrategy::Auto,
                config_path: Some(PathBuf::from("/Users/My Name/.config/agy/custom.json")),
            },
            &env,
        )
        .expect("format title command with config");
        assert_eq!(
            title_cmd,
            "agy-statusline --title --config '/Users/My Name/.config/agy/custom.json'"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn auto_falls_back_to_quoted_absolute_path_when_missing_or_non_executable_on_path() {
        let dir = temp_dir("auto_off_path");
        #[cfg(unix)]
        let _non_exec = create_test_binary(&dir, "agy-statusline", false);
        let empty_dir = dir.join("empty");
        fs::create_dir_all(&empty_dir).expect("create empty dir");

        let path_dir = if cfg!(unix) { &dir } else { &empty_dir };
        let path_env = std::env::join_paths([path_dir]).expect("join PATH");

        let unix_env = CommandEnv {
            path_env: Some(path_env),
            current_exe: Some(PathBuf::from("/Users/O'Brien/My Apps/agy-statusline")),
            is_windows: false,
        };
        let unix_cmd = format_hook_command(
            HookKind::StatusLine,
            &CommandFormatOptions::default(),
            &unix_env,
        )
        .expect("fallback to quoted posix path");
        assert_eq!(unix_cmd, "'/Users/O'\\''Brien/My Apps/agy-statusline'");

        let win_env = CommandEnv {
            path_env: None,
            current_exe: Some(PathBuf::from(
                r"C:\Program Files\Antigravity Tools\agy-statusline.exe",
            )),
            is_windows: true,
        };
        let win_cmd = format_hook_command(
            HookKind::Title,
            &CommandFormatOptions {
                strategy: CommandStrategy::Auto,
                config_path: Some(PathBuf::from(r"C:\My Configs\agy status.json")),
            },
            &win_env,
        )
        .expect("fallback to quoted windows path");
        assert_eq!(
            win_cmd,
            r#""C:\Program Files\Antigravity Tools\agy-statusline.exe" --title --config "C:\My Configs\agy status.json""#
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn explicit_strategies_handle_posix_and_windows_escaping() {
        let unix_env = CommandEnv {
            path_env: None,
            current_exe: None,
            is_windows: false,
        };
        let simple_abs = format_hook_command(
            HookKind::StatusLine,
            &CommandFormatOptions {
                strategy: CommandStrategy::AbsolutePath(PathBuf::from(
                    "/usr/local/bin/agy-statusline",
                )),
                config_path: Some(PathBuf::from("/etc/agy/statusline.json")),
            },
            &unix_env,
        )
        .expect("simple posix absolute path stays unquoted");
        assert_eq!(
            simple_abs,
            "/usr/local/bin/agy-statusline --config /etc/agy/statusline.json"
        );

        let bare = format_hook_command(
            HookKind::Title,
            &CommandFormatOptions {
                strategy: CommandStrategy::BareName,
                config_path: None,
            },
            &unix_env,
        )
        .expect("bare strategy");
        assert_eq!(bare, "agy-statusline --title");

        let win_env = CommandEnv {
            path_env: None,
            current_exe: None,
            is_windows: true,
        };
        let win_quoted_with_embedded_quote = format_hook_command(
            HookKind::StatusLine,
            &CommandFormatOptions {
                strategy: CommandStrategy::AbsolutePath(PathBuf::from(
                    r#"C:\My "Custom" Dir\agy-statusline.exe"#,
                )),
                config_path: None,
            },
            &win_env,
        )
        .expect("windows double-quote escaping");
        assert_eq!(
            win_quoted_with_embedded_quote,
            r#""C:\My \"Custom\" Dir\agy-statusline.exe""#
        );

        let custom = format_hook_command(
            HookKind::Title,
            &CommandFormatOptions {
                strategy: CommandStrategy::Custom(String::from("  npx agy-statusline --title  ")),
                config_path: None,
            },
            &unix_env,
        )
        .expect("custom command passes through trimmed");
        assert_eq!(custom, "npx agy-statusline --title");
    }

    #[test]
    fn tilde_relative_empty_custom_and_control_chars_are_rejected() {
        let env = CommandEnv {
            path_env: None,
            current_exe: None,
            is_windows: false,
        };

        assert!(matches!(
            format_hook_command(
                HookKind::StatusLine,
                &CommandFormatOptions {
                    strategy: CommandStrategy::AbsolutePath(PathBuf::from("~/bin/agy-statusline")),
                    config_path: None,
                },
                &env,
            ),
            Err(CommandFormatError::UnexpandedTildePath { .. })
        ));

        assert!(matches!(
            format_hook_command(
                HookKind::StatusLine,
                &CommandFormatOptions {
                    strategy: CommandStrategy::BareName,
                    config_path: Some(PathBuf::from("~/config.json")),
                },
                &env,
            ),
            Err(CommandFormatError::UnexpandedTildePath { .. })
        ));

        assert_eq!(
            format_hook_command(
                HookKind::StatusLine,
                &CommandFormatOptions {
                    strategy: CommandStrategy::Custom(String::from("   \t ")),
                    config_path: None,
                },
                &env,
            ),
            Err(CommandFormatError::EmptyCustomCommand)
        );

        assert!(matches!(
            format_hook_command(
                HookKind::StatusLine,
                &CommandFormatOptions {
                    strategy: CommandStrategy::AbsolutePath(PathBuf::from("bin/agy-statusline")),
                    config_path: None,
                },
                &env,
            ),
            Err(CommandFormatError::NotAbsolutePath { .. })
        ));

        assert_eq!(
            format_hook_command(
                HookKind::StatusLine,
                &CommandFormatOptions {
                    strategy: CommandStrategy::Auto,
                    config_path: None,
                },
                &env,
            ),
            Err(CommandFormatError::MissingCurrentExecutable)
        );

        let win_env = CommandEnv {
            path_env: None,
            current_exe: None,
            is_windows: true,
        };
        assert_eq!(
            format_hook_command(
                HookKind::StatusLine,
                &CommandFormatOptions {
                    strategy: CommandStrategy::AbsolutePath(PathBuf::from(
                        "C:\\Tools\\bad\npath\\agy-statusline.exe"
                    )),
                    config_path: None,
                },
                &win_env,
            ),
            Err(CommandFormatError::ControlCharacterInCommand)
        );
    }

    #[test]
    fn leading_token_parser_and_ownership_classifier_handle_quotes_and_wrappers() {
        assert_eq!(
            parse_leading_executable_token("'/Users/My Name/.local/bin/agy-statusline' --title"),
            Some(String::from("/Users/My Name/.local/bin/agy-statusline"))
        );
        assert_eq!(
            parse_leading_executable_token("'/Users/O'\\''Brien/bin/agy-statusline' --title"),
            Some(String::from("/Users/O'Brien/bin/agy-statusline"))
        );
        assert_eq!(
            parse_leading_executable_token(
                r#""C:\Tools\agy-statusline.exe" --config "C:\cfg.json""#
            ),
            Some(String::from(r"C:\Tools\agy-statusline.exe"))
        );
        assert_eq!(
            parse_leading_executable_token(r#""\\server\share\agy-statusline.exe" --title"#),
            Some(String::from(r"\\server\share\agy-statusline.exe"))
        );
        assert_eq!(
            parse_leading_executable_token(r"/Users/My\ Name/bin/agy-statusline --title"),
            Some(String::from("/Users/My Name/bin/agy-statusline"))
        );
        assert_eq!(
            parse_leading_executable_token("node /home/me/agy-statusline-wrapper.js"),
            Some(String::from("node"))
        );
        assert_eq!(parse_leading_executable_token("   "), None);

        assert!(is_agy_statusline_command("agy-statusline"));
        assert!(is_agy_statusline_command(
            "'/Users/My Name/.local/bin/agy-statusline' --title"
        ));
        assert!(is_agy_statusline_command(
            r#""C:\Tools\agy-statusline.exe" --config "C:\cfg.json""#
        ));
        assert!(is_agy_statusline_command(
            r#""C:\Tools\AGY-STATUSLINE.EXE" --title"#
        ));

        assert!(!is_agy_statusline_command(
            "node /home/me/agy-statusline-wrapper.js"
        ));
        assert!(!is_agy_statusline_command(
            "/usr/local/bin/agy-statusline-wrapper"
        ));
        assert!(!is_agy_statusline_command("sh -c 'agy-statusline'"));
        assert!(!is_agy_statusline_command(""));
    }
}
