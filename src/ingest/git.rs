//! Lock-safe, timeout-bounded Git subprocess runner and `C1`–`C3` collectors.

use std::fmt;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::ingest::context::{GitCoreInfo, GitRemoteEndpoint, GitRemoteInfo, GitWorktreeInfo};

/// Default wall-clock timeout applied to Git subprocesses, in milliseconds.
pub const DEFAULT_GIT_TIMEOUT_MS: u64 = 400;

/// Maximum number of bytes retained per output stream (`stdout` / `stderr`) from a subprocess.
pub const MAX_COMMAND_OUTPUT_BYTES: usize = 512 * 1024;

const POLL_INTERVAL: Duration = Duration::from_millis(2);
const MAX_ETXTBSY_RETRIES: usize = 25;

const GIT_PREFIX_ARGS: [&str; 5] = [
    "--no-optional-locks",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "gc.auto=0",
];

const GIT_ENVS: [(&str, &str); 3] = [
    ("GIT_OPTIONAL_LOCKS", "0"),
    ("GIT_TERMINAL_PROMPT", "0"),
    ("LC_ALL", "C"),
];

/// Captured output from a completed subprocess invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    /// Exit status code reported by the OS, or `None` if terminated by a signal.
    pub status_code: Option<i32>,
    /// `true` when the subprocess exited with status code `0`.
    pub success: bool,
    /// Captured `stdout` text, capped at [`MAX_COMMAND_OUTPUT_BYTES`].
    pub stdout: String,
    /// Captured `stderr` text, capped at [`MAX_COMMAND_OUTPUT_BYTES`].
    pub stderr: String,
    /// `true` if `stdout` exceeded [`MAX_COMMAND_OUTPUT_BYTES`] and was truncated.
    pub stdout_truncated: bool,
    /// `true` if `stderr` exceeded [`MAX_COMMAND_OUTPUT_BYTES`] and was truncated.
    pub stderr_truncated: bool,
}

/// Errors produced by [`run_command_with_timeout`] and Git collectors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    /// Subprocess failed to spawn (e.g., missing binary or invalid working directory).
    SpawnFailed(String),
    /// Subprocess exceeded its wall-clock timeout budget and was terminated.
    TimedOut {
        /// Configured timeout budget in milliseconds.
        timeout_ms: u64,
    },
    /// I/O error occurred while polling the child process or draining pipes.
    Io(String),
    /// Subprocess exited with an unexpected non-zero status code.
    NonZeroExit {
        /// Exit status code reported by the OS, if available.
        status_code: Option<i32>,
        /// Captured `stderr` output.
        stderr: String,
    },
    /// Subprocess output could not be parsed according to Git's expected format.
    ParseFailed(String),
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SpawnFailed(msg) => write!(f, "failed to spawn subprocess: {msg}"),
            Self::TimedOut { timeout_ms } => {
                write!(f, "subprocess timed out after {timeout_ms} ms")
            }
            Self::Io(msg) => write!(f, "subprocess I/O error: {msg}"),
            Self::NonZeroExit {
                status_code,
                stderr,
            } => write!(
                f,
                "subprocess exited with status {status_code:?}: {}",
                stderr.trim()
            ),
            Self::ParseFailed(msg) => write!(f, "failed to parse git output: {msg}"),
        }
    }
}

impl std::error::Error for CommandError {}

/// Parsed repository root and `.git` directory metadata from `git rev-parse`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevParseInfo {
    /// Working tree root returned by `--show-toplevel`.
    pub repo_root: String,
    /// Resolved `.git` directory path returned by `--git-dir`.
    pub git_dir: PathBuf,
    /// Resolved common `.git` directory path returned by `--git-common-dir`.
    pub git_common_dir: PathBuf,
}

/// Executes `program` in `cwd` with bounded pipe draining and a wall-clock `timeout`.
///
/// Both `stdout` and `stderr` are drained concurrently on dedicated reader threads (capped at
/// [`MAX_COMMAND_OUTPUT_BYTES`] in memory while draining remaining bytes to prevent OS pipe
/// deadlocks). If `timeout` expires before exit, the child is terminated with `kill()`, reaped
/// with `wait()`, and [`CommandError::TimedOut`] is returned.
///
/// # Errors
///
/// Returns [`CommandError::SpawnFailed`], [`CommandError::TimedOut`], or [`CommandError::Io`].
pub fn run_command_with_timeout(
    program: &str,
    args: &[&str],
    cwd: &Path,
    envs: &[(&str, &str)],
    timeout: Duration,
) -> Result<CommandOutput, CommandError> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in envs {
        cmd.env(key, value);
    }

    let deadline = Instant::now() + timeout;
    let mut child = spawn_with_etxtbsy_retry(|| cmd.spawn(), deadline)
        .map_err(|err| CommandError::SpawnFailed(err.to_string()))?;

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let stdout_handle =
        std::thread::spawn(move || read_stream_capped(stdout_pipe, MAX_COMMAND_OUTPUT_BYTES));
    let stderr_handle =
        std::thread::spawn(move || read_stream_capped(stderr_pipe, MAX_COMMAND_OUTPUT_BYTES));

    let timeout_ms = u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX);

    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                let now = Instant::now();
                if now >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = stdout_handle.join();
                    let _ = stderr_handle.join();
                    return Err(CommandError::TimedOut { timeout_ms });
                }
                std::thread::sleep(POLL_INTERVAL.min(deadline.saturating_duration_since(now)));
            }
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                return Err(CommandError::Io(err.to_string()));
            }
        }
    };

    let (stdout_bytes, stdout_truncated) = stdout_handle
        .join()
        .map_err(|_| CommandError::Io("stdout reader thread panicked".to_owned()))?
        .map_err(|err| CommandError::Io(err.to_string()))?;
    let (stderr_bytes, stderr_truncated) = stderr_handle
        .join()
        .map_err(|_| CommandError::Io("stderr reader thread panicked".to_owned()))?
        .map_err(|err| CommandError::Io(err.to_string()))?;

    Ok(CommandOutput {
        status_code: status.code(),
        success: status.success(),
        stdout: String::from_utf8_lossy(&stdout_bytes).into_owned(),
        stderr: String::from_utf8_lossy(&stderr_bytes).into_owned(),
        stdout_truncated,
        stderr_truncated,
    })
}

fn spawn_with_etxtbsy_retry<T, F>(mut spawn: F, deadline: Instant) -> std::io::Result<T>
where
    F: FnMut() -> std::io::Result<T>,
{
    let mut retries = 0usize;
    loop {
        match spawn() {
            Ok(child) => return Ok(child),
            Err(err)
                if err.kind() == std::io::ErrorKind::ExecutableFileBusy
                    && retries < MAX_ETXTBSY_RETRIES =>
            {
                let now = Instant::now();
                if now >= deadline {
                    return Err(err);
                }
                retries += 1;
                std::thread::sleep(POLL_INTERVAL.min(deadline.saturating_duration_since(now)));
            }
            Err(err) => return Err(err),
        }
    }
}

/// Runs `git_program` with lock-avoidance flags, non-interactive env vars, and `timeout`.
///
/// Prepends `--no-optional-locks -c core.fsmonitor=false -c gc.auto=0` and injects
/// `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`, and `LC_ALL=C`.
///
/// # Errors
///
/// Propagates subprocess spawn, timeout, or I/O errors from [`run_command_with_timeout`].
pub fn run_git_command(
    git_program: &str,
    cwd: &Path,
    git_args: &[&str],
    timeout: Duration,
) -> Result<CommandOutput, CommandError> {
    let mut full_args = Vec::with_capacity(GIT_PREFIX_ARGS.len() + git_args.len());
    full_args.extend_from_slice(&GIT_PREFIX_ARGS);
    full_args.extend_from_slice(git_args);
    run_command_with_timeout(git_program, &full_args, cwd, &GIT_ENVS, timeout)
}

fn read_stream_capped<R: Read>(stream: Option<R>, cap: usize) -> std::io::Result<(Vec<u8>, bool)> {
    let Some(mut reader) = stream else {
        return Ok((Vec::new(), false));
    };

    let mut out = Vec::new();
    let mut truncated = false;
    let mut buf = [0_u8; 8192];

    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        if out.len() < cap {
            let remaining = cap - out.len();
            let take_n = remaining.min(n);
            out.extend_from_slice(&buf[..take_n]);
            if take_n < n {
                truncated = true;
            }
        } else {
            truncated = true;
        }
    }

    Ok((out, truncated))
}

fn run_git_checked(
    git_program: &str,
    cwd: &Path,
    git_args: &[&str],
    deadline: Instant,
    total_timeout: Duration,
) -> Result<CommandOutput, CommandError> {
    let remaining = remaining_budget(deadline, total_timeout)?;
    let output = run_git_command(git_program, cwd, git_args, remaining)?;
    if output.success {
        Ok(output)
    } else {
        Err(CommandError::NonZeroExit {
            status_code: output.status_code,
            stderr: output.stderr,
        })
    }
}

fn remaining_budget(deadline: Instant, total_timeout: Duration) -> Result<Duration, CommandError> {
    let now = Instant::now();
    if now >= deadline {
        return Err(CommandError::TimedOut {
            timeout_ms: u64::try_from(total_timeout.as_millis()).unwrap_or(u64::MAX),
        });
    }
    Ok(deadline.saturating_duration_since(now))
}

/// Parses `git rev-parse --show-toplevel --git-dir --git-common-dir` output relative to `cwd`.
///
/// # Errors
///
/// Returns [`CommandError::ParseFailed`] if fewer than three non-empty lines are present.
pub fn parse_rev_parse(stdout: &str, cwd: &Path) -> Result<RevParseInfo, CommandError> {
    let mut lines = stdout
        .lines()
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| !line.is_empty());

    let repo_root = lines
        .next()
        .ok_or_else(|| CommandError::ParseFailed("missing --show-toplevel line".to_owned()))?
        .to_owned();
    let raw_git_dir = lines
        .next()
        .ok_or_else(|| CommandError::ParseFailed("missing --git-dir line".to_owned()))?;
    let raw_git_common_dir = lines
        .next()
        .ok_or_else(|| CommandError::ParseFailed("missing --git-common-dir line".to_owned()))?;

    Ok(RevParseInfo {
        repo_root,
        git_dir: resolve_git_path(raw_git_dir, cwd),
        git_common_dir: resolve_git_path(raw_git_common_dir, cwd),
    })
}

fn resolve_git_path(raw: &str, cwd: &Path) -> PathBuf {
    let raw_path = Path::new(raw);
    let joined = if raw_path.is_relative() {
        cwd.join(raw_path)
    } else {
        raw_path.to_path_buf()
    };
    let normalized = normalize_lexical(&joined);
    std::fs::canonicalize(&normalized).unwrap_or(normalized)
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut stack = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(stack.last(), Some(Component::Normal(_))) {
                    stack.pop();
                } else if !matches!(
                    stack.last(),
                    Some(Component::RootDir | Component::Prefix(_))
                ) {
                    stack.push(component);
                }
            }
            _ => stack.push(component),
        }
    }
    stack.into_iter().collect()
}

/// Parses `git status --porcelain=v2 --branch --show-stash` output into [`GitCoreInfo`].
///
/// `repo_root`, `insertions`, and `deletions` are left at their defaults (`""` and `None`) for
/// the caller to populate.
#[must_use]
pub fn parse_status_porcelain_v2(stdout: &str) -> GitCoreInfo {
    let mut info = GitCoreInfo::default();

    for raw_line in stdout.lines() {
        let line = raw_line.trim_end_matches('\r');
        if let Some(header) = line.strip_prefix("# ") {
            parse_status_header(header, &mut info);
        } else if line.starts_with("1 ") || line.starts_with("2 ") {
            if let Some(xy) = line.split_ascii_whitespace().nth(1) {
                let mut chars = xy.chars();
                let x = chars.next().unwrap_or('.');
                let y = chars.next().unwrap_or('.');
                if x != '.' {
                    info.staged_count = info.staged_count.saturating_add(1);
                }
                if y != '.' {
                    info.unstaged_count = info.unstaged_count.saturating_add(1);
                }
            }
        } else if line.starts_with("u ") {
            info.conflict_count = info.conflict_count.saturating_add(1);
        } else if line.starts_with("? ") {
            info.untracked_count = info.untracked_count.saturating_add(1);
        }
    }

    info.is_dirty = info.staged_count > 0
        || info.unstaged_count > 0
        || info.untracked_count > 0
        || info.conflict_count > 0;

    info
}

fn parse_status_header(header: &str, info: &mut GitCoreInfo) {
    if let Some(oid) = header.strip_prefix("branch.oid ") {
        if oid == "(initial)" {
            info.head_sha = None;
            info.short_sha = None;
        } else {
            info.head_sha = Some(oid.to_owned());
            info.short_sha = Some(oid.chars().take(7).collect());
        }
    } else if let Some(head) = header.strip_prefix("branch.head ") {
        if head == "(detached)" {
            info.detached = true;
            info.branch = None;
        } else {
            info.detached = false;
            info.branch = Some(head.to_owned());
        }
    } else if let Some(upstream) = header.strip_prefix("branch.upstream ") {
        info.upstream = Some(upstream.to_owned());
    } else if let Some(ab) = header.strip_prefix("branch.ab ") {
        let mut parts = ab.split_ascii_whitespace();
        if let Some(ahead_tok) = parts.next()
            && let Some(val) = ahead_tok.strip_prefix('+')
            && let Ok(parsed) = val.parse::<u32>()
        {
            info.ahead = parsed;
        }
        if let Some(behind_tok) = parts.next()
            && let Some(val) = behind_tok.strip_prefix('-')
            && let Ok(parsed) = val.parse::<u32>()
        {
            info.behind = parsed;
        }
    } else if let Some(stash) = header.strip_prefix("stash ")
        && let Ok(parsed) = stash.trim().parse::<u32>()
    {
        info.stash_count = parsed;
    }
}

/// Parses English `git diff --shortstat` output (`LC_ALL=C`) into `(insertions, deletions)`.
#[must_use]
pub fn parse_diff_shortstat(stdout: &str) -> (u64, u64) {
    let mut insertions = 0_u64;
    let mut deletions = 0_u64;

    for segment in stdout.split(',') {
        let trimmed = segment.trim();
        let Some(count_tok) = trimmed.split_ascii_whitespace().next() else {
            continue;
        };
        let Ok(count) = count_tok.parse::<u64>() else {
            continue;
        };
        if trimmed.contains("insertion") {
            insertions = insertions.saturating_add(count);
        } else if trimmed.contains("deletion") {
            deletions = deletions.saturating_add(count);
        }
    }

    (insertions, deletions)
}

/// Parses `git worktree list --porcelain` output together with [`RevParseInfo`] into [`GitWorktreeInfo`].
#[must_use]
pub fn parse_worktree_list_porcelain(stdout: &str, rev_parse: &RevParseInfo) -> GitWorktreeInfo {
    let mut main_worktree_path: Option<String> = None;
    let mut worktree_count = 0_usize;

    for raw_line in stdout.lines() {
        let line = raw_line.trim_end_matches('\r');
        if let Some(path) = line.strip_prefix("worktree ") {
            if main_worktree_path.is_none() {
                main_worktree_path = Some(path.to_owned());
            }
            worktree_count = worktree_count.saturating_add(1);
        }
    }

    let worktree_name = Path::new(&rev_parse.repo_root)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());

    GitWorktreeInfo {
        is_linked_worktree: rev_parse.git_dir != rev_parse.git_common_dir,
        worktree_name,
        main_worktree_path,
        worktree_count,
    }
}

/// Parses `git config --get-regexp ^remote\.(origin|upstream)\.url$` output into [`GitRemoteInfo`].
#[must_use]
pub fn parse_remote_config(stdout: &str) -> GitRemoteInfo {
    let mut origin: Option<GitRemoteEndpoint> = None;
    let mut upstream: Option<GitRemoteEndpoint> = None;

    for raw_line in stdout.lines() {
        let line = raw_line.trim_end_matches('\r').trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = split_first_whitespace(line) else {
            continue;
        };
        match key {
            "remote.origin.url" if origin.is_none() => {
                origin = Some(parse_remote_url("origin", value));
            }
            "remote.upstream.url" if upstream.is_none() => {
                upstream = Some(parse_remote_url("upstream", value));
            }
            _ => {}
        }
    }

    let is_fork = match (&origin, &upstream) {
        (Some(orig), Some(up)) => endpoints_differ(orig, up),
        _ => false,
    };

    GitRemoteInfo {
        origin,
        upstream,
        is_fork,
    }
}

fn split_first_whitespace(line: &str) -> Option<(&str, &str)> {
    let idx = line.find(char::is_whitespace)?;
    let key = &line[..idx];
    let rest = line[idx..].trim_start();
    if rest.is_empty() {
        None
    } else {
        Some((key, rest))
    }
}

fn endpoints_differ(origin: &GitRemoteEndpoint, upstream: &GitRemoteEndpoint) -> bool {
    match (
        (&origin.host, &origin.owner, &origin.repo),
        (&upstream.host, &upstream.owner, &upstream.repo),
    ) {
        ((Some(oh), Some(oo), Some(or)), (Some(uh), Some(uo), Some(ur))) => {
            !oh.eq_ignore_ascii_case(uh)
                || !oo.eq_ignore_ascii_case(uo)
                || !or.eq_ignore_ascii_case(ur)
        }
        _ => origin.raw_url != upstream.raw_url,
    }
}

/// Parses a Git remote URL (SCP-style SSH, `ssh://`, `http(s)://`, or `git://`) into [`GitRemoteEndpoint`].
///
/// Nested namespaces such as GitLab subgroups (`group/sub/repo.git`) are preserved in `owner`.
/// Unparseable or local filesystem URLs retain `raw_url` and leave structured fields as `None`.
#[must_use]
pub fn parse_remote_url(name: &str, raw_url: &str) -> GitRemoteEndpoint {
    let trimmed = raw_url.trim();
    let parsed = if let Some((scheme, rest)) = trimmed.split_once("://") {
        parse_scheme_remote_url(scheme, rest)
    } else {
        parse_scp_remote_url(trimmed)
    };

    match parsed {
        Some((host, owner, repo)) => {
            let web_url = Some(format!("https://{host}/{owner}/{repo}"));
            GitRemoteEndpoint {
                name: name.to_owned(),
                raw_url: trimmed.to_owned(),
                host: Some(host),
                owner: Some(owner),
                repo: Some(repo),
                web_url,
            }
        }
        None => GitRemoteEndpoint {
            name: name.to_owned(),
            raw_url: trimmed.to_owned(),
            host: None,
            owner: None,
            repo: None,
            web_url: None,
        },
    }
}

fn parse_scheme_remote_url(scheme: &str, rest: &str) -> Option<(String, String, String)> {
    let scheme_lower = scheme.to_ascii_lowercase();
    if !matches!(scheme_lower.as_str(), "http" | "https" | "ssh" | "git") {
        return None;
    }

    let (authority, path_part) = rest.split_once('/')?;
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = strip_port(host_port)?;
    let (owner, repo) = parse_owner_and_repo(path_part)?;
    Some((host, owner, repo))
}

fn parse_scp_remote_url(raw: &str) -> Option<(String, String, String)> {
    let (left, path_part) = raw.split_once(':')?;
    if left.is_empty()
        || path_part.is_empty()
        || left.contains('/')
        || left.contains('\\')
        || left.chars().any(char::is_whitespace)
    {
        return None;
    }
    // Reject Windows drive-letter local paths such as `C:\repo` or `C:/repo`.
    if left.len() == 1
        && left.as_bytes()[0].is_ascii_alphabetic()
        && (path_part.starts_with('\\') || path_part.starts_with('/'))
    {
        return None;
    }

    let host_raw = left.rsplit_once('@').map_or(left, |(_, host)| host);
    let host = strip_port(host_raw)?;
    let (owner, repo) = parse_owner_and_repo(path_part)?;
    Some((host, owner, repo))
}

fn strip_port(host_port: &str) -> Option<String> {
    let trimmed = host_port.trim();
    if trimmed.is_empty() {
        return None;
    }
    let host = if let Some(rest) = trimmed.strip_prefix('[') {
        let (addr, _) = rest.split_once(']')?;
        addr
    } else if let Some((h, port)) = trimmed.rsplit_once(':') {
        if port.chars().all(|c| c.is_ascii_digit()) {
            h
        } else {
            return None;
        }
    } else {
        trimmed
    };

    if host.is_empty() || host.chars().any(char::is_whitespace) {
        None
    } else {
        Some(host.to_owned())
    }
}

fn parse_owner_and_repo(path_part: &str) -> Option<(String, String)> {
    let clean = path_part.trim_matches('/');
    let without_git = clean
        .strip_suffix(".git")
        .unwrap_or(clean)
        .trim_matches('/');
    let segments: Vec<&str> = without_git
        .split('/')
        .filter(|seg| !seg.is_empty())
        .collect();
    if segments.len() < 2 {
        return None;
    }
    let repo = (*segments.last()?).to_owned();
    let owner = segments[..segments.len() - 1].join("/");
    if owner.is_empty() || repo.is_empty() {
        return None;
    }
    Some((owner, repo))
}

/// Collects core Git repository status (`C1`) using the system `git` executable.
///
/// # Errors
///
/// Returns [`CommandError`] if `git` cannot be spawned, times out, exits non-zero, or emits
/// unparseable `rev-parse` output.
pub fn collect_git_core(
    cwd: &Path,
    include_diff_stats: bool,
    timeout: Duration,
) -> Result<GitCoreInfo, CommandError> {
    collect_git_core_with_program("git", cwd, include_diff_stats, timeout)
}

/// Collects core Git repository status (`C1`) using a caller-specified `git_program`.
///
/// # Errors
///
/// Returns [`CommandError`] if `git_program` cannot be spawned, times out, exits non-zero, or
/// emits unparseable `rev-parse` output.
pub fn collect_git_core_with_program(
    git_program: &str,
    cwd: &Path,
    include_diff_stats: bool,
    timeout: Duration,
) -> Result<GitCoreInfo, CommandError> {
    let deadline = Instant::now() + timeout;

    let rev_out = run_git_checked(
        git_program,
        cwd,
        &[
            "rev-parse",
            "--show-toplevel",
            "--git-dir",
            "--git-common-dir",
        ],
        deadline,
        timeout,
    )?;
    let rev_parse = parse_rev_parse(&rev_out.stdout, cwd)?;

    let status_out = run_git_checked(
        git_program,
        cwd,
        &["status", "--porcelain=v2", "--branch", "--show-stash"],
        deadline,
        timeout,
    )?;
    let mut info = parse_status_porcelain_v2(&status_out.stdout);
    info.repo_root = rev_parse.repo_root;

    if include_diff_stats {
        let unstaged_out = run_git_checked(
            git_program,
            cwd,
            &["diff", "--shortstat"],
            deadline,
            timeout,
        )?;
        let cached_out = run_git_checked(
            git_program,
            cwd,
            &["diff", "--cached", "--shortstat"],
            deadline,
            timeout,
        )?;
        let (u_ins, u_del) = parse_diff_shortstat(&unstaged_out.stdout);
        let (s_ins, s_del) = parse_diff_shortstat(&cached_out.stdout);
        info.insertions = Some(u_ins.saturating_add(s_ins));
        info.deletions = Some(u_del.saturating_add(s_del));
    }

    Ok(info)
}

/// Collects Git worktree metadata (`C2`) using the system `git` executable.
///
/// # Errors
///
/// Returns [`CommandError`] if `git` cannot be spawned, times out, exits non-zero, or emits
/// unparseable `rev-parse` output.
pub fn collect_git_worktree(
    cwd: &Path,
    timeout: Duration,
) -> Result<GitWorktreeInfo, CommandError> {
    collect_git_worktree_with_program("git", cwd, timeout)
}

/// Collects Git worktree metadata (`C2`) using a caller-specified `git_program`.
///
/// # Errors
///
/// Returns [`CommandError`] if `git_program` cannot be spawned, times out, exits non-zero, or
/// emits unparseable `rev-parse` output.
pub fn collect_git_worktree_with_program(
    git_program: &str,
    cwd: &Path,
    timeout: Duration,
) -> Result<GitWorktreeInfo, CommandError> {
    let deadline = Instant::now() + timeout;

    let rev_out = run_git_checked(
        git_program,
        cwd,
        &[
            "rev-parse",
            "--show-toplevel",
            "--git-dir",
            "--git-common-dir",
        ],
        deadline,
        timeout,
    )?;
    let rev_parse = parse_rev_parse(&rev_out.stdout, cwd)?;

    let list_out = run_git_checked(
        git_program,
        cwd,
        &["worktree", "list", "--porcelain"],
        deadline,
        timeout,
    )?;

    Ok(parse_worktree_list_porcelain(&list_out.stdout, &rev_parse))
}

/// Collects Git `origin` and `upstream` remote metadata (`C3`) using the system `git` executable.
///
/// Exit code `1` from `git config --get-regexp` (meaning zero matching remotes) is treated as an
/// empty [`GitRemoteInfo`] rather than an error.
///
/// # Errors
///
/// Returns [`CommandError`] if `git` cannot be spawned, times out, or fails with an exit code
/// other than `0` or `1`.
pub fn collect_git_remote(cwd: &Path, timeout: Duration) -> Result<GitRemoteInfo, CommandError> {
    collect_git_remote_with_program("git", cwd, timeout)
}

/// Collects Git `origin` and `upstream` remote metadata (`C3`) using a caller-specified `git_program`.
///
/// Exit code `1` from `git config --get-regexp` (meaning zero matching remotes) is treated as an
/// empty [`GitRemoteInfo`] rather than an error.
///
/// # Errors
///
/// Returns [`CommandError`] if `git_program` cannot be spawned, times out, or fails with an exit
/// code other than `0` or `1`.
pub fn collect_git_remote_with_program(
    git_program: &str,
    cwd: &Path,
    timeout: Duration,
) -> Result<GitRemoteInfo, CommandError> {
    let output = run_git_command(
        git_program,
        cwd,
        &[
            "config",
            "--get-regexp",
            r"^remote\.(origin|upstream)\.url$",
        ],
        timeout,
    )?;

    if output.success {
        Ok(parse_remote_config(&output.stdout))
    } else if output.status_code == Some(1) {
        Ok(GitRemoteInfo::default())
    } else {
        Err(CommandError::NonZeroExit {
            status_code: output.status_code,
            stderr: output.stderr,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rev_parse_relative_and_worktree_paths() {
        let regular = parse_rev_parse(
            "/repo\n../../.git\n../../.git\n",
            Path::new("/repo/crates/app"),
        )
        .expect("valid rev-parse output should succeed");
        assert_eq!(regular.repo_root, "/repo");
        assert_eq!(regular.git_dir, regular.git_common_dir);
        assert_eq!(regular.git_dir, PathBuf::from("/repo/.git"));

        let linked = parse_rev_parse(
            "/worktrees/feat-x\n/repo/.git/worktrees/feat-x\n/repo/.git\n",
            Path::new("/worktrees/feat-x"),
        )
        .expect("linked worktree rev-parse output should succeed");
        assert_eq!(linked.repo_root, "/worktrees/feat-x");
        assert_ne!(linked.git_dir, linked.git_common_dir);

        let missing_line = parse_rev_parse("/repo\n.git\n", Path::new("/repo"));
        assert!(matches!(missing_line, Err(CommandError::ParseFailed(_))));
    }

    #[test]
    fn parses_status_porcelain_v2_normal_unborn_detached_and_conflicts() {
        let normal = "\
# branch.oid 0123456789abcdef0123456789abcdef01234567
# branch.head main
# branch.upstream origin/main
# branch.ab +3 -2
# stash 4
1 M. N... 100644 100644 100644 abc def src/a.rs
1 .M N... 100644 100644 100644 abc def src/b.rs
1 MM N... 100644 100644 100644 abc def src/both.rs
2 R. N... 100644 100644 100644 abc def R100 src/new.rs\tsrc/old.rs
u UU N... 100644 100644 100644 100644 a b c conflict.rs
? untracked.txt
! ignored.log
";
        let info = parse_status_porcelain_v2(normal);
        assert_eq!(info.branch.as_deref(), Some("main"));
        assert!(!info.detached);
        assert_eq!(
            info.head_sha.as_deref(),
            Some("0123456789abcdef0123456789abcdef01234567")
        );
        assert_eq!(info.short_sha.as_deref(), Some("0123456"));
        assert_eq!(info.upstream.as_deref(), Some("origin/main"));
        assert_eq!(info.ahead, 3);
        assert_eq!(info.behind, 2);
        assert_eq!(info.stash_count, 4);
        assert_eq!(info.staged_count, 3);
        assert_eq!(info.unstaged_count, 2);
        assert_eq!(info.conflict_count, 1);
        assert_eq!(info.untracked_count, 1);
        assert!(info.is_dirty);

        let unborn_clean = "\
# branch.oid (initial)
# branch.head main
";
        let unborn = parse_status_porcelain_v2(unborn_clean);
        assert_eq!(unborn.branch.as_deref(), Some("main"));
        assert_eq!(unborn.head_sha, None);
        assert_eq!(unborn.short_sha, None);
        assert!(!unborn.is_dirty);

        let detached = "\
# branch.oid fedcba9876543210fedcba9876543210fedcba98
# branch.head (detached)
";
        let det = parse_status_porcelain_v2(detached);
        assert!(det.detached);
        assert_eq!(det.branch, None);
        assert_eq!(det.short_sha.as_deref(), Some("fedcba9"));
        assert!(!det.is_dirty);
    }

    #[test]
    fn parses_diff_shortstat_variants() {
        assert_eq!(parse_diff_shortstat(""), (0, 0));
        assert_eq!(
            parse_diff_shortstat(" 1 file changed, 1 insertion(+)\n"),
            (1, 0)
        );
        assert_eq!(
            parse_diff_shortstat(" 2 files changed, 7 deletions(-)\n"),
            (0, 7)
        );
        assert_eq!(
            parse_diff_shortstat(" 3 files changed, 14 insertions(+), 5 deletions(-)\n"),
            (14, 5)
        );
        assert_eq!(parse_diff_shortstat(" 1 file changed\n"), (0, 0));
    }

    #[test]
    fn parses_worktree_list_porcelain_for_main_and_linked_worktrees() {
        let porcelain = "\
worktree /repo
HEAD 0123456789abcdef0123456789abcdef01234567
branch refs/heads/main

worktree /worktrees/feat-alpha
HEAD fedcba9876543210fedcba9876543210fedcba98
branch refs/heads/feat/alpha

";
        let linked_rev = RevParseInfo {
            repo_root: "/worktrees/feat-alpha".to_owned(),
            git_dir: PathBuf::from("/repo/.git/worktrees/feat-alpha"),
            git_common_dir: PathBuf::from("/repo/.git"),
        };
        let linked = parse_worktree_list_porcelain(porcelain, &linked_rev);
        assert!(linked.is_linked_worktree);
        assert_eq!(linked.worktree_name.as_deref(), Some("feat-alpha"));
        assert_eq!(linked.main_worktree_path.as_deref(), Some("/repo"));
        assert_eq!(linked.worktree_count, 2);

        let main_rev = RevParseInfo {
            repo_root: "/repo".to_owned(),
            git_dir: PathBuf::from("/repo/.git"),
            git_common_dir: PathBuf::from("/repo/.git"),
        };
        let main = parse_worktree_list_porcelain(porcelain, &main_rev);
        assert!(!main.is_linked_worktree);
        assert_eq!(main.worktree_name.as_deref(), Some("repo"));
        assert_eq!(main.main_worktree_path.as_deref(), Some("/repo"));
        assert_eq!(main.worktree_count, 2);
    }

    #[test]
    fn parses_remote_urls_and_detects_forks() {
        let ssh = parse_remote_url("origin", "git@github.com:alice/agy-statusline.git");
        assert_eq!(ssh.host.as_deref(), Some("github.com"));
        assert_eq!(ssh.owner.as_deref(), Some("alice"));
        assert_eq!(ssh.repo.as_deref(), Some("agy-statusline"));
        assert_eq!(
            ssh.web_url.as_deref(),
            Some("https://github.com/alice/agy-statusline")
        );

        let ssh_scheme = parse_remote_url(
            "origin",
            "ssh://git@gitlab.example.com:2222/team/sub/repo.git",
        );
        assert_eq!(ssh_scheme.host.as_deref(), Some("gitlab.example.com"));
        assert_eq!(ssh_scheme.owner.as_deref(), Some("team/sub"));
        assert_eq!(ssh_scheme.repo.as_deref(), Some("repo"));
        assert_eq!(
            ssh_scheme.web_url.as_deref(),
            Some("https://gitlab.example.com/team/sub/repo")
        );

        let https = parse_remote_url("upstream", "https://user@github.com/org/agy-statusline");
        assert_eq!(https.host.as_deref(), Some("github.com"));
        assert_eq!(https.owner.as_deref(), Some("org"));
        assert_eq!(https.repo.as_deref(), Some("agy-statusline"));
        assert_eq!(
            https.web_url.as_deref(),
            Some("https://github.com/org/agy-statusline")
        );

        let local_win = parse_remote_url("origin", r"C:\repos\local.git");
        assert_eq!(local_win.host, None);
        assert_eq!(local_win.web_url, None);

        let fork_cfg = "\
remote.origin.url git@github.com:alice/agy-statusline.git
remote.upstream.url https://github.com/org/agy-statusline.git
";
        let fork = parse_remote_config(fork_cfg);
        assert!(fork.is_fork);
        assert!(fork.origin.is_some());
        assert!(fork.upstream.is_some());

        let same_cfg = "\
remote.origin.url git@github.com:Org/Agy.git
remote.upstream.url https://github.com/org/agy.git
";
        let not_fork = parse_remote_config(same_cfg);
        assert!(!not_fork.is_fork);
    }

    #[cfg(unix)]
    #[test]
    fn run_command_with_timeout_handles_timeouts_and_large_outputs_without_deadlock() {
        let cwd = std::env::temp_dir();

        let err = run_command_with_timeout(
            "/bin/sh",
            &["-c", "exec sleep 5"],
            &cwd,
            &[],
            Duration::from_millis(40),
        )
        .expect_err("sleeping subprocess should time out");
        assert!(matches!(err, CommandError::TimedOut { .. }));

        // Exceed both typical 64 KiB pipe buffers and MAX_COMMAND_OUTPUT_BYTES (512 KiB).
        let out = run_command_with_timeout(
            "/bin/sh",
            &["-c", "dd if=/dev/zero bs=1024 count=600 2>/dev/null"],
            &cwd,
            &[],
            Duration::from_secs(2),
        )
        .expect("large output should complete without pipe deadlock");
        assert!(out.success);
        assert!(out.stdout_truncated);
        assert_eq!(out.stdout.len(), MAX_COMMAND_OUTPUT_BYTES);
        assert!(!out.stderr_truncated);
    }

    #[cfg(unix)]
    #[test]
    fn run_git_command_injects_lock_safe_flags_and_env() {
        let script = "#!/bin/sh\nprintf '%s\\n' \"$@\"\nprintf 'ENV:%s:%s:%s\\n' \"$GIT_OPTIONAL_LOCKS\" \"$GIT_TERMINAL_PROMPT\" \"$LC_ALL\"\n";
        let dir = std::env::temp_dir().join(format!("agy-git-flags-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bin_path = dir.join("fake-git");
        std::fs::write(&bin_path, script).unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&bin_path).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&bin_path, perms).unwrap();
        }

        let res = run_git_command(
            bin_path.to_str().unwrap(),
            &dir,
            &["status", "--porcelain=v2"],
            Duration::from_secs(1),
        )
        .expect("fake git should run");
        let _ = std::fs::remove_dir_all(&dir);

        assert!(res.success);
        let lines: Vec<&str> = res.stdout.lines().collect();
        assert_eq!(
            lines,
            vec![
                "--no-optional-locks",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "gc.auto=0",
                "status",
                "--porcelain=v2",
                "ENV:0:0:C",
            ]
        );
    }

    #[test]
    fn spawn_with_etxtbsy_retry_recovers_from_transient_busy_and_fails_fast_on_other_errors() {
        let mut attempts = 0usize;
        let result = spawn_with_etxtbsy_retry(
            || {
                attempts += 1;
                if attempts < 3 {
                    Err(std::io::Error::new(
                        std::io::ErrorKind::ExecutableFileBusy,
                        "Text file busy",
                    ))
                } else {
                    Ok("spawned")
                }
            },
            Instant::now() + Duration::from_secs(1),
        );
        assert_eq!(result.expect("should succeed after retries"), "spawned");
        assert_eq!(attempts, 3);

        let mut non_retry_attempts = 0usize;
        let err = spawn_with_etxtbsy_retry::<(), _>(
            || {
                non_retry_attempts += 1;
                Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "missing binary",
                ))
            },
            Instant::now() + Duration::from_secs(1),
        )
        .expect_err("NotFound must not retry");
        assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
        assert_eq!(non_retry_attempts, 1);
    }
}
