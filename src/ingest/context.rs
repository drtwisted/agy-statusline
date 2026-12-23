//! Normalized render context, collector snapshot models, and v2 collector extension seam.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ingest::payload::{PayloadDecodeResult, PayloadDecodeStatus, StdinPayload};
use crate::ingest::subagents::SubagentsTrackerSnapshot;

/// Line-1 transcript start timestamp state (`B1` collector for `session_clock`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TranscriptStart {
    /// Line 1 contained a valid RFC 3339 `"created_at"` timestamp.
    Available {
        /// Parsed UTC Unix timestamp in milliseconds.
        created_at_epoch_ms: u64,
        /// Raw RFC 3339 timestamp string from line 1.
        raw: String,
    },
    /// Transcript path was omitted, file does not exist yet, or file is empty (0 bytes).
    ///
    /// Pending states are never negatively cached so `session_clock` appears immediately
    /// after turn 1 flushes.
    #[default]
    Pending,
    /// Line 1 exceeded the read cap, was invalid UTF-8/JSON, or lacked a valid `"created_at"`.
    Invalid {
        /// Diagnostic description explaining why line 1 could not be parsed.
        reason: String,
    },
}

/// Core Git repository status snapshot (`C1` collector).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GitCoreInfo {
    /// Canonical repository root path returned by `git rev-parse --show-toplevel`.
    pub repo_root: String,
    /// Current branch name, or `None` when detached.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Whether `HEAD` is in detached state.
    pub detached: bool,
    /// Full `HEAD` commit SHA, or `None` on an unborn repository.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head_sha: Option<String>,
    /// Abbreviated 7-character `HEAD` commit SHA, or `None` on an unborn repository.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short_sha: Option<String>,
    /// Configured upstream tracking branch name (e.g., `"origin/main"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upstream: Option<String>,
    /// Commits ahead of upstream.
    pub ahead: u32,
    /// Commits behind upstream.
    pub behind: u32,
    /// Whether any staged, unstaged, untracked, or conflicted changes exist.
    pub is_dirty: bool,
    /// Number of staged index entries.
    pub staged_count: u32,
    /// Number of modified/deleted unstaged entries.
    pub unstaged_count: u32,
    /// Number of untracked files.
    pub untracked_count: u32,
    /// Number of unmerged conflict entries.
    pub conflict_count: u32,
    /// Number of entries in the Git stash.
    pub stash_count: u32,
    /// Total added lines across unstaged and staged diffs when diff stats are demanded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub insertions: Option<u64>,
    /// Total deleted lines across unstaged and staged diffs when diff stats are demanded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deletions: Option<u64>,
}

/// Git worktree metadata snapshot (`C2` collector).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GitWorktreeInfo {
    /// `true` when the active working tree is a linked worktree (`git-dir != git-common-dir`).
    pub is_linked_worktree: bool,
    /// Directory basename or label of the active worktree.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worktree_name: Option<String>,
    /// Path to the primary/main worktree root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_worktree_path: Option<String>,
    /// Total number of worktrees attached to the repository.
    pub worktree_count: usize,
}

/// Parsed Git remote endpoint metadata for a single remote (`origin` or `upstream`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GitRemoteEndpoint {
    /// Remote name (`"origin"` or `"upstream"`).
    pub name: String,
    /// Raw configured remote URL string.
    pub raw_url: String,
    /// Parsed Git host (e.g., `"github.com"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// Parsed repository owner or namespace (supports nested GitLab groups).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Parsed repository name without `.git` suffix.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    /// Derived browseable HTTPS URL suitable for OSC-8 terminal links.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub web_url: Option<String>,
}

/// Git remote and fork topology snapshot (`C3` collector).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GitRemoteInfo {
    /// Parsed `origin` remote endpoint, if configured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<GitRemoteEndpoint>,
    /// Parsed `upstream` remote endpoint, if configured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upstream: Option<GitRemoteEndpoint>,
    /// `true` when both `origin` and `upstream` exist and point to distinct repositories.
    pub is_fork: bool,
}

/// Aggregated Git collector snapshots attached to [`RenderContext`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GitInfo {
    /// Core repository status (`C1`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub core: Option<GitCoreInfo>,
    /// Worktree topology metadata (`C2`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worktree: Option<GitWorktreeInfo>,
    /// Remote and fork metadata (`C3`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote: Option<GitRemoteInfo>,
}

/// Host RAM usage snapshot (`D5` collector).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MemoryInfo {
    /// Total physical RAM in bytes.
    pub total_bytes: u64,
    /// Used physical RAM in bytes.
    pub used_bytes: u64,
    /// Available physical RAM in bytes.
    pub available_bytes: u64,
    /// Percentage of total physical RAM currently used (`0.0..=100.0`).
    pub used_percentage: f64,
}

/// Read-only context passed to v2 [`Collector`] extensions during ingestion.
#[derive(Debug, Clone, Copy)]
pub struct CollectorInput<'a> {
    /// Decoded Antigravity CLI `stdin` payload.
    pub payload: &'a StdinPayload,
    /// Resolved working directory (`workspace.current_dir` -> `cwd` -> `workspace.project_dir`).
    pub effective_cwd: Option<&'a str>,
    /// Evaluation timestamp in UTC Unix milliseconds.
    pub now_epoch_ms: u64,
    /// Canonical Git repository root when core Git metadata has already been resolved.
    pub git_repo_root: Option<&'a str>,
}

impl<'a> CollectorInput<'a> {
    /// Builds a [`CollectorInput`] from a decoded payload and evaluation timestamp.
    #[must_use]
    pub fn new(payload: &'a StdinPayload, now_epoch_ms: u64) -> Self {
        Self {
            payload,
            effective_cwd: payload.effective_cwd(),
            now_epoch_ms,
            git_repo_root: None,
        }
    }

    /// Attaches an optional resolved Git repository root path.
    #[must_use]
    pub const fn with_git_repo_root(mut self, git_repo_root: Option<&'a str>) -> Self {
        self.git_repo_root = git_repo_root;
        self
    }
}

/// Extension interface for v2 local or cached collectors (`B2`–`B5`, `C4`, `D4`).
///
/// Implementations are invoked only when their [`Collector::id`] appears in
/// [`crate::ingest::demand::DataDemand::custom_collectors`].
pub trait Collector: Send + Sync {
    /// Stable unique collector identifier stored as the key in [`RenderContext::extensions`].
    fn id(&self) -> &'static str;

    /// Collects optional opaque JSON data for the current render pass.
    fn collect(&self, input: &CollectorInput<'_>) -> Option<Value>;
}

/// Normalized render snapshot passed from the ingestion layer to Wave 5 widgets and Wave 6 layout.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RenderContext {
    /// Decoded Antigravity CLI `stdin` payload.
    pub payload: StdinPayload,
    /// Classification of `stdin` payload decoding (`Valid`, `EmptyInput`, or `Malformed`).
    pub payload_status: PayloadDecodeStatus,
    /// Evaluation timestamp in UTC Unix milliseconds.
    pub now_epoch_ms: u64,
    /// Line-1 transcript start timestamp state (`B1`).
    pub transcript_start: TranscriptStart,
    /// Optional Git collector bundle (`C1`–`C3`), populated when demanded in a Git workspace.
    pub git: Option<GitInfo>,
    /// Optional host memory snapshot (`D5`), populated when demanded.
    pub memory: Option<MemoryInfo>,
    /// Optional rolling subagent batch and stale counts (`subagents`), populated when demanded.
    pub subagents_tracker: Option<SubagentsTrackerSnapshot>,
    /// Opaque extension map populated by callers or registered v2 [`Collector`] implementations.
    pub extensions: BTreeMap<String, Value>,
}

impl RenderContext {
    /// Constructs a [`RenderContext`] from a decoded [`StdinPayload`], status, and timestamp.
    #[must_use]
    pub fn new(
        payload: StdinPayload,
        payload_status: PayloadDecodeStatus,
        now_epoch_ms: u64,
    ) -> Self {
        Self {
            payload,
            payload_status,
            now_epoch_ms,
            transcript_start: TranscriptStart::default(),
            git: None,
            memory: None,
            subagents_tracker: None,
            extensions: BTreeMap::new(),
        }
    }

    /// Constructs a [`RenderContext`] directly from a [`PayloadDecodeResult`] and timestamp.
    #[must_use]
    pub fn from_decode_result(result: PayloadDecodeResult, now_epoch_ms: u64) -> Self {
        Self::new(result.payload, result.status, now_epoch_ms)
    }

    /// Returns the effective working directory with precedence:
    /// `workspace.current_dir` -> `cwd` -> `workspace.project_dir`.
    #[must_use]
    pub fn effective_cwd(&self) -> Option<&str> {
        self.payload.effective_cwd()
    }

    /// Inserts or replaces an extension entry keyed by `collector_id`.
    pub fn insert_extension(
        &mut self,
        collector_id: impl Into<String>,
        value: Value,
    ) -> Option<Value> {
        self.extensions.insert(collector_id.into(), value)
    }

    /// Retrieves a previously populated extension value by collector ID.
    #[must_use]
    pub fn extension(&self, collector_id: &str) -> Option<&Value> {
        self.extensions.get(collector_id)
    }

    /// Executes a v2 [`Collector`] against this context and stores its output under `collector.id()`.
    ///
    /// Returns `true` if the collector produced `Some(Value)`, or `false` if it returned `None`.
    pub fn collect_extension(&mut self, collector: &dyn Collector) -> bool {
        let git_root = self
            .git
            .as_ref()
            .and_then(|git| git.core.as_ref())
            .map(|core| core.repo_root.as_str());
        let input =
            CollectorInput::new(&self.payload, self.now_epoch_ms).with_git_repo_root(git_root);
        if let Some(value) = collector.collect(&input) {
            self.extensions.insert(collector.id().to_owned(), value);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::ingest::payload::{WorkspacePayload, decode_stdin_payload};

    struct StubCollector {
        id: &'static str,
        emit: bool,
    }

    impl Collector for StubCollector {
        fn id(&self) -> &'static str {
            self.id
        }

        fn collect(&self, input: &CollectorInput<'_>) -> Option<Value> {
            self.emit.then(|| {
                json!({
                    "cwd": input.effective_cwd,
                    "now": input.now_epoch_ms,
                    "git_root": input.git_repo_root,
                })
            })
        }
    }

    #[test]
    fn cacheable_snapshot_structs_round_trip_via_serde_json() {
        let core = GitCoreInfo {
            repo_root: "/repo".to_owned(),
            branch: Some("main".to_owned()),
            detached: false,
            head_sha: Some("0123456789abcdef0123456789abcdef01234567".to_owned()),
            short_sha: Some("0123456".to_owned()),
            upstream: Some("origin/main".to_owned()),
            ahead: 2,
            behind: 1,
            is_dirty: true,
            staged_count: 1,
            unstaged_count: 2,
            untracked_count: 3,
            conflict_count: 0,
            stash_count: 1,
            insertions: Some(42),
            deletions: Some(7),
        };
        let core_round_trip: GitCoreInfo =
            serde_json::from_str(&serde_json::to_string(&core).unwrap()).unwrap();
        assert_eq!(core_round_trip, core);

        let worktree = GitWorktreeInfo {
            is_linked_worktree: true,
            worktree_name: Some("feat-x".to_owned()),
            main_worktree_path: Some("/repo".to_owned()),
            worktree_count: 3,
        };
        let worktree_round_trip: GitWorktreeInfo =
            serde_json::from_str(&serde_json::to_string(&worktree).unwrap()).unwrap();
        assert_eq!(worktree_round_trip, worktree);

        let remote = GitRemoteInfo {
            origin: Some(GitRemoteEndpoint {
                name: "origin".to_owned(),
                raw_url: "git@github.com:alice/agy.git".to_owned(),
                host: Some("github.com".to_owned()),
                owner: Some("alice".to_owned()),
                repo: Some("agy".to_owned()),
                web_url: Some("https://github.com/alice/agy".to_owned()),
            }),
            upstream: Some(GitRemoteEndpoint {
                name: "upstream".to_owned(),
                raw_url: "https://github.com/org/agy.git".to_owned(),
                host: Some("github.com".to_owned()),
                owner: Some("org".to_owned()),
                repo: Some("agy".to_owned()),
                web_url: Some("https://github.com/org/agy".to_owned()),
            }),
            is_fork: true,
        };
        let remote_round_trip: GitRemoteInfo =
            serde_json::from_str(&serde_json::to_string(&remote).unwrap()).unwrap();
        assert_eq!(remote_round_trip, remote);

        let memory = MemoryInfo {
            total_bytes: 16_000_000_000,
            used_bytes: 8_000_000_000,
            available_bytes: 8_000_000_000,
            used_percentage: 50.0,
        };
        let memory_round_trip: MemoryInfo =
            serde_json::from_str(&serde_json::to_string(&memory).unwrap()).unwrap();
        assert_eq!(memory_round_trip, memory);

        let transcript = TranscriptStart::Available {
            created_at_epoch_ms: 1_765_488_000_000,
            raw: "2026-12-11T21:20:00Z".to_owned(),
        };
        let transcript_round_trip: TranscriptStart =
            serde_json::from_str(&serde_json::to_string(&transcript).unwrap()).unwrap();
        assert_eq!(transcript_round_trip, transcript);
    }

    #[test]
    fn render_context_retains_payload_effective_cwd_and_extensions() {
        let decode = decode_stdin_payload(
            br#"{"cwd": "/fallback", "workspace": {"current_dir": "/active", "project_dir": "/root"}}"#,
        );
        let mut ctx = RenderContext::from_decode_result(decode, 1_700_000_000_000);
        assert_eq!(ctx.effective_cwd(), Some("/active"));
        assert_eq!(ctx.transcript_start, TranscriptStart::Pending);
        assert!(ctx.git.is_none());
        assert!(ctx.memory.is_none());

        ctx.git = Some(GitInfo {
            core: Some(GitCoreInfo {
                repo_root: "/root".to_owned(),
                ..GitCoreInfo::default()
            }),
            ..GitInfo::default()
        });

        let collector = StubCollector {
            id: "pr_status",
            emit: true,
        };
        assert!(ctx.collect_extension(&collector));
        assert_eq!(
            ctx.extension("pr_status"),
            Some(&json!({
                "cwd": "/active",
                "now": 1_700_000_000_000_u64,
                "git_root": "/root",
            }))
        );

        let silent = StubCollector {
            id: "noop",
            emit: false,
        };
        assert!(!ctx.collect_extension(&silent));
        assert!(ctx.extension("noop").is_none());

        ctx.insert_extension("custom_cmd", json!("ok"));
        assert_eq!(ctx.extension("custom_cmd"), Some(&json!("ok")));

        let default_ctx = RenderContext {
            payload: StdinPayload {
                workspace: Some(WorkspacePayload {
                    current_dir: None,
                    project_dir: Some("/project".to_owned()),
                    extra: BTreeMap::new(),
                }),
                ..StdinPayload::default()
            },
            ..RenderContext::default()
        };
        assert_eq!(default_ctx.effective_cwd(), Some("/project"));
    }
}
