//! Deterministic canonical mock state scenarios (`idle`, `working`, `tool_confirm`, `high_context`, `error`).

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use crate::ingest::{
    AgentPayload, ContextWindowPayload, CostPayload, CurrentUsagePayload, GitCoreInfo, GitInfo,
    GitRemoteEndpoint, GitRemoteInfo, GitWorktreeInfo, MemoryInfo, ModelPayload,
    PayloadDecodeStatus, QuotaBucketPayload, RenderContext, SandboxPayload, StdinPayload,
    SubagentPayload, SubagentsTrackerSnapshot, TranscriptStart, VcsPayload, VimPayload,
    WorkspacePayload,
};

/// Fixed UTC evaluation timestamp anchor (`2026-12-12T10:30:00Z`) for deterministic mocks.
pub const MOCK_NOW_EPOCH_MS: u64 = 1_797_071_400_000;

/// Built-in deterministic mock state scenarios for offline testing and TUI previews.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MockScenario {
    /// Quiet idle workspace with healthy headroom and clean repo.
    Idle,
    /// Active coding session with running subagents, dirty Git tree, and forked remote.
    Working,
    /// Agent blocked awaiting explicit user tool confirmation.
    ToolConfirm,
    /// Long-running session near context window exhaustion (>85% / >200k).
    HighContext,
    /// Agent in `ERROR` state with critical context/quota pressure.
    Error,
}

impl MockScenario {
    /// All five canonical mock scenarios in display order.
    pub const ALL: &[Self] = &[
        Self::Idle,
        Self::Working,
        Self::ToolConfirm,
        Self::HighContext,
        Self::Error,
    ];

    /// Canonical `snake_case` identifier for this scenario.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Working => "working",
            Self::ToolConfirm => "tool_confirm",
            Self::HighContext => "high_context",
            Self::Error => "error",
        }
    }

    /// Human-readable label shown in the TUI mock state switcher.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Working => "Working",
            Self::ToolConfirm => "Tool Confirm",
            Self::HighContext => "High Context",
            Self::Error => "Error",
        }
    }

    /// Concise description of what this scenario simulates.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Idle => "Idle agent with clean Git repository and ample context/quota.",
            Self::Working => "Active turn with subagents, dirty working tree, and fork upstream.",
            Self::ToolConfirm => "Agent paused awaiting confirmation for a pending tool call.",
            Self::HighContext => "Long session exceeding 200k tokens with high context occupancy.",
            Self::Error => "Agent in ERROR state with near-exhausted context and low quota.",
        }
    }

    /// Builds a complete, deterministic [`RenderContext`] for this scenario without any I/O.
    #[must_use]
    pub fn build_context(self) -> RenderContext {
        match self {
            Self::Idle => build_idle_context(),
            Self::Working => build_working_context(),
            Self::ToolConfirm => build_tool_confirm_context(),
            Self::HighContext => build_high_context(),
            Self::Error => build_error_context(),
        }
    }
}

impl fmt::Display for MockScenario {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

/// Error returned when parsing a [`MockScenario`] from a string fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseMockScenarioError {
    input: String,
}

impl fmt::Display for ParseMockScenarioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown mock scenario {:?}", self.input)
    }
}

impl std::error::Error for ParseMockScenarioError {}

impl FromStr for MockScenario {
    type Err = ParseMockScenarioError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "idle" => Ok(Self::Idle),
            "working" => Ok(Self::Working),
            "tool_confirm" | "tool-confirm" => Ok(Self::ToolConfirm),
            "high_context" | "high-context" => Ok(Self::HighContext),
            "error" => Ok(Self::Error),
            _ => Err(ParseMockScenarioError {
                input: s.to_owned(),
            }),
        }
    }
}

fn quota_bucket(
    remaining_fraction: f64,
    reset_time: &str,
    reset_in_seconds: u64,
) -> QuotaBucketPayload {
    QuotaBucketPayload {
        remaining_fraction: Some(remaining_fraction),
        remaining_amount: Some((remaining_fraction * 1_000.0).round()),
        reset_time: Some(reset_time.to_owned()),
        reset_in_seconds: Some(reset_in_seconds),
        disabled: Some(false),
        extra: BTreeMap::new(),
    }
}

fn mock_quota(
    gemini_5h: (f64, &str, u64),
    gemini_weekly: (f64, &str, u64),
    third_party_5h: (f64, &str, u64),
    third_party_weekly: (f64, &str, u64),
) -> BTreeMap<String, QuotaBucketPayload> {
    BTreeMap::from([
        (
            "gemini-5h".to_owned(),
            quota_bucket(gemini_5h.0, gemini_5h.1, gemini_5h.2),
        ),
        (
            "gemini-weekly".to_owned(),
            quota_bucket(gemini_weekly.0, gemini_weekly.1, gemini_weekly.2),
        ),
        (
            "3p-5h".to_owned(),
            quota_bucket(third_party_5h.0, third_party_5h.1, third_party_5h.2),
        ),
        (
            "3p-weekly".to_owned(),
            quota_bucket(
                third_party_weekly.0,
                third_party_weekly.1,
                third_party_weekly.2,
            ),
        ),
    ])
}

fn mock_remote(is_fork: bool) -> GitRemoteInfo {
    let origin = Some(GitRemoteEndpoint {
        name: "origin".to_owned(),
        raw_url: "git@github.com:shyguy/agy-statusline.git".to_owned(),
        host: Some("github.com".to_owned()),
        owner: Some("shyguy".to_owned()),
        repo: Some("agy-statusline".to_owned()),
        web_url: Some("https://github.com/shyguy/agy-statusline".to_owned()),
    });
    let upstream = is_fork.then(|| GitRemoteEndpoint {
        name: "upstream".to_owned(),
        raw_url: "https://github.com/drtwisted/agy-statusline.git".to_owned(),
        host: Some("github.com".to_owned()),
        owner: Some("drtwisted".to_owned()),
        repo: Some("agy-statusline".to_owned()),
        web_url: Some("https://github.com/drtwisted/agy-statusline".to_owned()),
    });
    GitRemoteInfo {
        origin,
        upstream,
        is_fork,
    }
}

fn mock_memory(used_gib: u64, total_gib: u64) -> MemoryInfo {
    const GIB: u64 = 1_024 * 1_024 * 1_024;
    let total_bytes = total_gib * GIB;
    let used_bytes = used_gib * GIB;
    let available_bytes = total_bytes.saturating_sub(used_bytes);
    let used_percentage = if total_bytes == 0 {
        0.0
    } else {
        (used_bytes as f64 / total_bytes as f64) * 100.0
    };
    MemoryInfo {
        total_bytes,
        used_bytes,
        available_bytes,
        used_percentage,
    }
}

fn build_idle_context() -> RenderContext {
    let payload = StdinPayload {
        cwd: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
        session_id: Some("mock-sess-idle".to_owned()),
        conversation_id: Some("mock-conv-idle".to_owned()),
        conversation_title: Some("Review statusline presets".to_owned()),
        workspace: Some(WorkspacePayload {
            current_dir: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
            project_dir: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
            extra: BTreeMap::new(),
        }),
        version: Some("2.4.0".to_owned()),
        product: Some("antigravity-cli".to_owned()),
        terminal_width: Some(120),
        model: Some(ModelPayload {
            id: Some("gemini-helium".to_owned()),
            display_name: Some("Gemini Helium".to_owned()),
            effort: Some("low".to_owned()),
            extra: BTreeMap::new(),
        }),
        context_window: Some(ContextWindowPayload {
            total_input_tokens: Some(19_400),
            total_output_tokens: Some(3_600),
            context_window_size: Some(1_048_576),
            used_percentage: Some(2.2),
            remaining_percentage: Some(97.8),
            current_usage: Some(CurrentUsagePayload {
                input_tokens: Some(12_000),
                output_tokens: Some(900),
                cache_read_input_tokens: Some(6_400),
                extra: BTreeMap::new(),
            }),
            extra: BTreeMap::new(),
        }),
        exceeds_200k_tokens: Some(false),
        agent_state: Some("IDLE".to_owned()),
        agent: Some(AgentPayload {
            name: Some("default".to_owned()),
            current_tool: None,
            step_index: Some(4),
            error_message: None,
            extra: BTreeMap::new(),
        }),
        subagents: Vec::new(),
        artifact_count: Some(1),
        task_count: Some(2),
        pending_input_count: Some(0),
        tool_confirmation_pending: Some(false),
        cycle_mode: Some("auto".to_owned()),
        sandbox: Some(SandboxPayload::from_mode("workspace-write")),
        vim: Some(VimPayload {
            enabled: Some(false),
            mode: Some("INSERT".to_owned()),
            extra: BTreeMap::new(),
        }),
        email: Some("dev@example.com".to_owned()),
        plan_tier: Some("pro".to_owned()),
        quota: mock_quota(
            (0.92, "2026-12-12T15:00:00Z", 16_200),
            (0.88, "2026-12-17T10:30:00Z", 432_000),
            (1.0, "2026-12-12T15:30:00Z", 18_000),
            (0.95, "2026-12-18T10:30:00Z", 518_400),
        ),
        cost: Some(CostPayload {
            total_usd: Some(0.18),
            subagent_usd: Some(0.0),
            estimated: Some(true),
            extra: BTreeMap::new(),
        }),
        vcs: Some(VcsPayload {
            vcs_type: Some("git".to_owned()),
            extra: BTreeMap::new(),
        }),
        ..StdinPayload::default()
    };

    RenderContext {
        payload,
        payload_status: PayloadDecodeStatus::Valid,
        now_epoch_ms: MOCK_NOW_EPOCH_MS,
        transcript_start: TranscriptStart::Available {
            created_at_epoch_ms: 1_797_070_920_000,
            raw: "2026-12-12T10:22:00Z".to_owned(),
        },
        git: Some(GitInfo {
            core: Some(GitCoreInfo {
                repo_root: "/Users/shyguy/playground/agy-statusline".to_owned(),
                branch: Some("main".to_owned()),
                detached: false,
                head_sha: Some("0123456789abcdef0123456789abcdef01234567".to_owned()),
                short_sha: Some("0123456".to_owned()),
                upstream: Some("origin/main".to_owned()),
                ahead: 0,
                behind: 0,
                is_dirty: false,
                staged_count: 0,
                unstaged_count: 0,
                untracked_count: 0,
                conflict_count: 0,
                stash_count: 0,
                insertions: Some(0),
                deletions: Some(0),
            }),
            worktree: Some(GitWorktreeInfo {
                is_linked_worktree: false,
                worktree_name: Some("agy-statusline".to_owned()),
                main_worktree_path: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
                worktree_count: 1,
            }),
            remote: Some(mock_remote(false)),
        }),
        memory: Some(mock_memory(12, 32)),
        subagents_tracker: None,
        extensions: BTreeMap::new(),
    }
}

fn build_working_context() -> RenderContext {
    let payload = StdinPayload {
        cwd: Some("/Users/shyguy/playground/agy-statusline/src".to_owned()),
        session_id: Some("mock-sess-working".to_owned()),
        conversation_id: Some("mock-conv-working".to_owned()),
        conversation_title: Some("Implement Wave 5 widget contract".to_owned()),
        workspace: Some(WorkspacePayload {
            current_dir: Some("/Users/shyguy/playground/agy-statusline/src".to_owned()),
            project_dir: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
            extra: BTreeMap::new(),
        }),
        version: Some("2.4.0".to_owned()),
        product: Some("antigravity-cli".to_owned()),
        terminal_width: Some(128),
        model: Some(ModelPayload {
            id: Some("gemini-neon".to_owned()),
            display_name: Some("Gemini Neon".to_owned()),
            effort: Some("high".to_owned()),
            extra: BTreeMap::new(),
        }),
        context_window: Some(ContextWindowPayload {
            total_input_tokens: Some(336_600),
            total_output_tokens: Some(51_400),
            context_window_size: Some(1_048_576),
            used_percentage: Some(37.0),
            remaining_percentage: Some(63.0),
            current_usage: Some(CurrentUsagePayload {
                input_tokens: Some(46_000),
                output_tokens: Some(3_400),
                cache_read_input_tokens: Some(24_000),
                extra: BTreeMap::new(),
            }),
            extra: BTreeMap::new(),
        }),
        exceeds_200k_tokens: Some(false),
        agent_state: Some("WORKING".to_owned()),
        agent: Some(AgentPayload {
            name: Some("coder".to_owned()),
            current_tool: Some("edit_file".to_owned()),
            step_index: Some(12),
            error_message: None,
            extra: BTreeMap::new(),
        }),
        subagents: vec![
            SubagentPayload {
                id: Some("sub-1".to_owned()),
                role: Some("Codebase Researcher".to_owned()),
                state: Some("WORKING".to_owned()),
                extra: BTreeMap::new(),
            },
            SubagentPayload {
                id: Some("sub-2".to_owned()),
                role: Some("Test Runner".to_owned()),
                state: Some("IDLE".to_owned()),
                extra: BTreeMap::new(),
            },
        ],
        artifact_count: Some(3),
        task_count: Some(5),
        pending_input_count: Some(0),
        tool_confirmation_pending: Some(false),
        cycle_mode: Some("auto".to_owned()),
        sandbox: Some(SandboxPayload::from_mode("workspace-write")),
        vim: Some(VimPayload {
            enabled: Some(true),
            mode: Some("NORMAL".to_owned()),
            extra: BTreeMap::new(),
        }),
        email: Some("dev@example.com".to_owned()),
        plan_tier: Some("max".to_owned()),
        quota: mock_quota(
            (0.84, "2026-12-12T13:45:00Z", 11_700),
            (0.79, "2026-12-16T10:30:00Z", 345_600),
            (0.68, "2026-12-12T15:00:00Z", 16_200),
            (0.72, "2026-12-17T10:30:00Z", 432_000),
        ),
        cost: Some(CostPayload {
            total_usd: Some(1.42),
            subagent_usd: Some(0.36),
            estimated: Some(true),
            extra: BTreeMap::new(),
        }),
        vcs: Some(VcsPayload {
            vcs_type: Some("git".to_owned()),
            extra: BTreeMap::new(),
        }),
        ..StdinPayload::default()
    };

    RenderContext {
        payload,
        payload_status: PayloadDecodeStatus::Valid,
        now_epoch_ms: MOCK_NOW_EPOCH_MS,
        transcript_start: TranscriptStart::Available {
            created_at_epoch_ms: 1_797_069_960_000,
            raw: "2026-12-12T10:06:00Z".to_owned(),
        },
        git: Some(GitInfo {
            core: Some(GitCoreInfo {
                repo_root: "/Users/shyguy/playground/agy-statusline".to_owned(),
                branch: Some("feat/wave-5-widgets".to_owned()),
                detached: false,
                head_sha: Some("abcdef0123456789abcdef0123456789abcdef01".to_owned()),
                short_sha: Some("abcdef0".to_owned()),
                upstream: Some("origin/feat/wave-5-widgets".to_owned()),
                ahead: 2,
                behind: 1,
                is_dirty: true,
                staged_count: 2,
                unstaged_count: 3,
                untracked_count: 1,
                conflict_count: 0,
                stash_count: 1,
                insertions: Some(148),
                deletions: Some(29),
            }),
            worktree: Some(GitWorktreeInfo {
                is_linked_worktree: true,
                worktree_name: Some("wt-wave5".to_owned()),
                main_worktree_path: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
                worktree_count: 2,
            }),
            remote: Some(mock_remote(true)),
        }),
        memory: Some(mock_memory(18, 32)),
        subagents_tracker: Some(SubagentsTrackerSnapshot {
            active: 1,
            total: 2,
            stale: 2,
        }),
        extensions: BTreeMap::new(),
    }
}

fn build_tool_confirm_context() -> RenderContext {
    let payload = StdinPayload {
        cwd: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
        session_id: Some("mock-sess-confirm".to_owned()),
        conversation_id: Some("mock-conv-confirm".to_owned()),
        conversation_title: Some("Approve migration script".to_owned()),
        workspace: Some(WorkspacePayload {
            current_dir: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
            project_dir: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
            extra: BTreeMap::new(),
        }),
        version: Some("2.4.0".to_owned()),
        product: Some("antigravity-cli".to_owned()),
        terminal_width: Some(110),
        model: Some(ModelPayload {
            id: Some("gemini-carbon".to_owned()),
            display_name: Some("Gemini Carbon".to_owned()),
            effort: Some("medium".to_owned()),
            extra: BTreeMap::new(),
        }),
        context_window: Some(ContextWindowPayload {
            total_input_tokens: Some(44_800),
            total_output_tokens: Some(5_500),
            context_window_size: Some(1_048_576),
            used_percentage: Some(4.8),
            remaining_percentage: Some(95.2),
            current_usage: Some(CurrentUsagePayload {
                input_tokens: Some(31_000),
                output_tokens: Some(1_800),
                cache_read_input_tokens: Some(14_000),
                extra: BTreeMap::new(),
            }),
            extra: BTreeMap::new(),
        }),
        exceeds_200k_tokens: Some(false),
        agent_state: Some("TOOL_USE".to_owned()),
        agent: Some(AgentPayload {
            name: Some("default".to_owned()),
            current_tool: Some("run_command".to_owned()),
            step_index: Some(9),
            error_message: None,
            extra: BTreeMap::new(),
        }),
        subagents: vec![SubagentPayload {
            id: Some("sub-audit".to_owned()),
            role: Some("Security Reviewer".to_owned()),
            state: Some("IDLE".to_owned()),
            extra: BTreeMap::new(),
        }],
        artifact_count: Some(2),
        task_count: Some(3),
        pending_input_count: Some(1),
        tool_confirmation_pending: Some(true),
        cycle_mode: Some("ask".to_owned()),
        sandbox: Some(SandboxPayload::from_mode("read-only")),
        vim: Some(VimPayload {
            enabled: Some(true),
            mode: Some("INSERT".to_owned()),
            extra: BTreeMap::new(),
        }),
        email: Some("dev@example.com".to_owned()),
        plan_tier: Some("enterprise".to_owned()),
        quota: mock_quota(
            (0.74, "2026-12-12T13:15:00Z", 9_900),
            (0.69, "2026-12-15T22:30:00Z", 302_400),
            (0.62, "2026-12-12T14:30:00Z", 14_400),
            (0.80, "2026-12-17T10:30:00Z", 432_000),
        ),
        cost: Some(CostPayload {
            total_usd: Some(0.64),
            subagent_usd: Some(0.12),
            estimated: Some(true),
            extra: BTreeMap::new(),
        }),
        vcs: Some(VcsPayload {
            vcs_type: Some("git".to_owned()),
            extra: BTreeMap::new(),
        }),
        ..StdinPayload::default()
    };

    RenderContext {
        payload,
        payload_status: PayloadDecodeStatus::Valid,
        now_epoch_ms: MOCK_NOW_EPOCH_MS,
        transcript_start: TranscriptStart::Available {
            created_at_epoch_ms: 1_797_070_560_000,
            raw: "2026-12-12T10:16:00Z".to_owned(),
        },
        git: Some(GitInfo {
            core: Some(GitCoreInfo {
                repo_root: "/Users/shyguy/playground/agy-statusline".to_owned(),
                branch: Some("chore/db-migrations".to_owned()),
                detached: false,
                head_sha: Some("11223344556677889900aabbccddeeff00112233".to_owned()),
                short_sha: Some("1122334".to_owned()),
                upstream: Some("origin/chore/db-migrations".to_owned()),
                ahead: 1,
                behind: 0,
                is_dirty: true,
                staged_count: 1,
                unstaged_count: 1,
                untracked_count: 0,
                conflict_count: 0,
                stash_count: 0,
                insertions: Some(24),
                deletions: Some(8),
            }),
            worktree: Some(GitWorktreeInfo {
                is_linked_worktree: false,
                worktree_name: Some("agy-statusline".to_owned()),
                main_worktree_path: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
                worktree_count: 1,
            }),
            remote: Some(mock_remote(false)),
        }),
        memory: Some(mock_memory(15, 32)),
        subagents_tracker: Some(SubagentsTrackerSnapshot {
            active: 1,
            total: 1,
            stale: 0,
        }),
        extensions: BTreeMap::new(),
    }
}

fn build_high_context() -> RenderContext {
    let payload = StdinPayload {
        cwd: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
        session_id: Some("mock-sess-high-ctx".to_owned()),
        conversation_id: Some("mock-conv-high-ctx".to_owned()),
        conversation_title: Some("Refactor layout engine and render pipeline".to_owned()),
        workspace: Some(WorkspacePayload {
            current_dir: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
            project_dir: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
            extra: BTreeMap::new(),
        }),
        version: Some("2.4.0".to_owned()),
        product: Some("antigravity-cli".to_owned()),
        terminal_width: Some(100),
        model: Some(ModelPayload {
            id: Some("gemini-neon".to_owned()),
            display_name: Some("Gemini Neon".to_owned()),
            effort: Some("xhigh".to_owned()),
            extra: BTreeMap::new(),
        }),
        context_window: Some(ContextWindowPayload {
            total_input_tokens: Some(816_800),
            total_output_tokens: Some(110_200),
            context_window_size: Some(1_048_576),
            used_percentage: Some(88.4),
            remaining_percentage: Some(11.6),
            current_usage: Some(CurrentUsagePayload {
                input_tokens: Some(161_200),
                output_tokens: Some(15_600),
                cache_read_input_tokens: Some(112_000),
                extra: BTreeMap::new(),
            }),
            extra: BTreeMap::new(),
        }),
        exceeds_200k_tokens: Some(true),
        agent_state: Some("WORKING".to_owned()),
        agent: Some(AgentPayload {
            name: Some("architect".to_owned()),
            current_tool: Some("cargo".to_owned()),
            step_index: Some(41),
            error_message: None,
            extra: BTreeMap::new(),
        }),
        subagents: vec![
            SubagentPayload {
                id: Some("sub-a".to_owned()),
                role: Some("Layout Builder".to_owned()),
                state: Some("WORKING".to_owned()),
                extra: BTreeMap::new(),
            },
            SubagentPayload {
                id: Some("sub-b".to_owned()),
                role: Some("Renderer Verifier".to_owned()),
                state: Some("WORKING".to_owned()),
                extra: BTreeMap::new(),
            },
            SubagentPayload {
                id: Some("sub-c".to_owned()),
                role: Some("Doc Auditor".to_owned()),
                state: Some("IDLE".to_owned()),
                extra: BTreeMap::new(),
            },
        ],
        artifact_count: Some(6),
        task_count: Some(8),
        pending_input_count: Some(0),
        tool_confirmation_pending: Some(false),
        cycle_mode: Some("plan".to_owned()),
        sandbox: Some(SandboxPayload::from_mode("workspace-write")),
        vim: Some(VimPayload {
            enabled: Some(true),
            mode: Some("VISUAL".to_owned()),
            extra: BTreeMap::new(),
        }),
        email: Some("dev@example.com".to_owned()),
        plan_tier: Some("max".to_owned()),
        quota: mock_quota(
            (0.24, "2026-12-12T11:50:00Z", 4_800),
            (0.42, "2026-12-14T10:30:00Z", 172_800),
            (0.71, "2026-12-12T13:30:00Z", 10_800),
            (0.65, "2026-12-15T10:30:00Z", 259_200),
        ),
        cost: Some(CostPayload {
            total_usd: Some(6.48),
            subagent_usd: Some(2.15),
            estimated: Some(true),
            extra: BTreeMap::new(),
        }),
        vcs: Some(VcsPayload {
            vcs_type: Some("git".to_owned()),
            extra: BTreeMap::new(),
        }),
        ..StdinPayload::default()
    };

    RenderContext {
        payload,
        payload_status: PayloadDecodeStatus::Valid,
        now_epoch_ms: MOCK_NOW_EPOCH_MS,
        transcript_start: TranscriptStart::Available {
            created_at_epoch_ms: 1_797_066_720_000,
            raw: "2026-12-12T09:12:00Z".to_owned(),
        },
        git: Some(GitInfo {
            core: Some(GitCoreInfo {
                repo_root: "/Users/shyguy/playground/agy-statusline".to_owned(),
                branch: Some("refactor/render-pipeline".to_owned()),
                detached: false,
                head_sha: Some("deadbeefdeadbeefdeadbeefdeadbeefdeadbeef".to_owned()),
                short_sha: Some("deadbee".to_owned()),
                upstream: Some("origin/refactor/render-pipeline".to_owned()),
                ahead: 5,
                behind: 2,
                is_dirty: true,
                staged_count: 4,
                unstaged_count: 5,
                untracked_count: 2,
                conflict_count: 0,
                stash_count: 2,
                insertions: Some(412),
                deletions: Some(189),
            }),
            worktree: Some(GitWorktreeInfo {
                is_linked_worktree: true,
                worktree_name: Some("wt-render".to_owned()),
                main_worktree_path: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
                worktree_count: 3,
            }),
            remote: Some(mock_remote(true)),
        }),
        memory: Some(mock_memory(26, 32)),
        subagents_tracker: Some(SubagentsTrackerSnapshot {
            active: 2,
            total: 3,
            stale: 4,
        }),
        extensions: BTreeMap::new(),
    }
}

fn build_error_context() -> RenderContext {
    let payload = StdinPayload {
        cwd: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
        session_id: Some("mock-sess-error".to_owned()),
        conversation_id: Some("mock-conv-error".to_owned()),
        conversation_title: Some("Investigate upstream timeout".to_owned()),
        workspace: Some(WorkspacePayload {
            current_dir: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
            project_dir: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
            extra: BTreeMap::new(),
        }),
        version: Some("2.4.0".to_owned()),
        product: Some("antigravity-cli".to_owned()),
        terminal_width: Some(96),
        model: Some(ModelPayload {
            id: Some("gemini-carbon".to_owned()),
            display_name: Some("Gemini Carbon".to_owned()),
            effort: Some("high".to_owned()),
            extra: BTreeMap::new(),
        }),
        context_window: Some(ContextWindowPayload {
            total_input_tokens: Some(945_200),
            total_output_tokens: Some(84_500),
            context_window_size: Some(1_048_576),
            used_percentage: Some(98.2),
            remaining_percentage: Some(1.8),
            current_usage: Some(CurrentUsagePayload {
                input_tokens: Some(182_200),
                output_tokens: Some(14_200),
                cache_read_input_tokens: Some(120_000),
                extra: BTreeMap::new(),
            }),
            extra: BTreeMap::new(),
        }),
        exceeds_200k_tokens: Some(true),
        agent_state: Some("ERROR".to_owned()),
        agent: Some(AgentPayload {
            name: Some("default".to_owned()),
            current_tool: Some("run_command".to_owned()),
            step_index: Some(29),
            error_message: Some("Upstream tool execution timed out".to_owned()),
            extra: BTreeMap::new(),
        }),
        subagents: Vec::new(),
        artifact_count: Some(4),
        task_count: Some(6),
        pending_input_count: Some(2),
        tool_confirmation_pending: Some(false),
        cycle_mode: Some("manual".to_owned()),
        sandbox: Some(SandboxPayload::from_mode("workspace-write")),
        vim: Some(VimPayload {
            enabled: Some(true),
            mode: Some("NORMAL".to_owned()),
            extra: BTreeMap::new(),
        }),
        email: Some("dev@example.com".to_owned()),
        plan_tier: Some("pro".to_owned()),
        quota: mock_quota(
            (0.05, "2026-12-12T10:48:00Z", 1_080),
            (0.12, "2026-12-13T10:30:00Z", 86_400),
            (0.35, "2026-12-12T11:30:00Z", 3_600),
            (0.50, "2026-12-14T10:30:00Z", 172_800),
        ),
        cost: Some(CostPayload {
            total_usd: Some(2.94),
            subagent_usd: Some(0.58),
            estimated: Some(true),
            extra: BTreeMap::new(),
        }),
        vcs: Some(VcsPayload {
            vcs_type: Some("git".to_owned()),
            extra: BTreeMap::new(),
        }),
        ..StdinPayload::default()
    };

    RenderContext {
        payload,
        payload_status: PayloadDecodeStatus::Valid,
        now_epoch_ms: MOCK_NOW_EPOCH_MS,
        transcript_start: TranscriptStart::Available {
            created_at_epoch_ms: 1_797_069_480_000,
            raw: "2026-12-12T09:58:00Z".to_owned(),
        },
        git: Some(GitInfo {
            core: Some(GitCoreInfo {
                repo_root: "/Users/shyguy/playground/agy-statusline".to_owned(),
                branch: Some("fix/timeout-retry".to_owned()),
                detached: false,
                head_sha: Some("99887766554433221100ffeeddccbbaa99887766".to_owned()),
                short_sha: Some("9988776".to_owned()),
                upstream: Some("origin/fix/timeout-retry".to_owned()),
                ahead: 1,
                behind: 3,
                is_dirty: true,
                staged_count: 0,
                unstaged_count: 2,
                untracked_count: 1,
                conflict_count: 1,
                stash_count: 0,
                insertions: Some(35),
                deletions: Some(19),
            }),
            worktree: Some(GitWorktreeInfo {
                is_linked_worktree: false,
                worktree_name: Some("agy-statusline".to_owned()),
                main_worktree_path: Some("/Users/shyguy/playground/agy-statusline".to_owned()),
                worktree_count: 1,
            }),
            remote: Some(mock_remote(false)),
        }),
        memory: Some(mock_memory(29, 32)),
        subagents_tracker: None,
        extensions: BTreeMap::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_five_scenarios_parse_round_trip_and_build_deterministic_contexts() {
        assert_eq!(MockScenario::ALL.len(), 5);

        for &scenario in MockScenario::ALL {
            assert_eq!(scenario.id().parse::<MockScenario>().unwrap(), scenario);
            assert!(!scenario.display_name().is_empty());
            assert!(!scenario.description().is_empty());

            let ctx_a = scenario.build_context();
            let ctx_b = scenario.build_context();
            assert_eq!(ctx_a, ctx_b);
            assert_eq!(ctx_a.now_epoch_ms, MOCK_NOW_EPOCH_MS);
            assert_eq!(ctx_a.payload_status, PayloadDecodeStatus::Valid);
            assert!(matches!(
                ctx_a.transcript_start,
                TranscriptStart::Available { .. }
            ));
            assert!(ctx_a.git.as_ref().and_then(|g| g.core.as_ref()).is_some());
            assert!(
                ctx_a
                    .git
                    .as_ref()
                    .and_then(|g| g.worktree.as_ref())
                    .is_some()
            );
            assert!(ctx_a.git.as_ref().and_then(|g| g.remote.as_ref()).is_some());
            assert!(ctx_a.memory.is_some());
            assert!(ctx_a.payload.quota.len() >= 2);
            assert!(ctx_a.payload.cost.is_some());
        }

        assert!("unknown".parse::<MockScenario>().is_err());
        assert_eq!(
            "tool-confirm".parse::<MockScenario>().unwrap(),
            MockScenario::ToolConfirm
        );
        assert_eq!(
            "HIGH_CONTEXT".parse::<MockScenario>().unwrap(),
            MockScenario::HighContext
        );
    }

    #[test]
    fn scenario_contexts_expose_distinct_state_markers() {
        let idle = MockScenario::Idle.build_context();
        assert_eq!(idle.payload.agent_state.as_deref(), Some("IDLE"));
        assert_eq!(idle.payload.tool_confirmation_pending, Some(false));
        assert_eq!(idle.subagents_tracker, None);

        let working = MockScenario::Working.build_context();
        assert_eq!(working.payload.agent_state.as_deref(), Some("WORKING"));
        assert!(!working.payload.subagents.is_empty());
        assert_eq!(
            working.subagents_tracker,
            Some(SubagentsTrackerSnapshot {
                active: 1,
                total: 2,
                stale: 2,
            })
        );
        assert!(
            working
                .git
                .as_ref()
                .unwrap()
                .remote
                .as_ref()
                .unwrap()
                .is_fork
        );

        let confirm = MockScenario::ToolConfirm.build_context();
        assert_eq!(confirm.payload.tool_confirmation_pending, Some(true));
        assert_eq!(
            confirm.subagents_tracker,
            Some(SubagentsTrackerSnapshot {
                active: 1,
                total: 1,
                stale: 0,
            })
        );

        let high = MockScenario::HighContext.build_context();
        assert_eq!(high.payload.exceeds_200k_tokens, Some(true));
        assert_eq!(
            high.subagents_tracker,
            Some(SubagentsTrackerSnapshot {
                active: 2,
                total: 3,
                stale: 4,
            })
        );
        assert!(
            high.payload
                .context_window
                .as_ref()
                .and_then(|cw| cw.used_percentage)
                .unwrap()
                > 80.0
        );

        let err = MockScenario::Error.build_context();
        assert_eq!(err.payload.agent_state.as_deref(), Some("ERROR"));
        assert_eq!(err.subagents_tracker, None);
        assert!(
            err.payload
                .agent
                .as_ref()
                .and_then(|a| a.error_message.as_deref())
                .is_some()
        );
    }

    #[test]
    fn all_five_scenarios_expose_four_bucket_antigravity_quota_maps() {
        let expected_keys: Vec<&str> = vec!["3p-5h", "3p-weekly", "gemini-5h", "gemini-weekly"];
        for &scenario in MockScenario::ALL {
            let ctx = scenario.build_context();
            let keys: Vec<&str> = ctx.payload.quota.keys().map(String::as_str).collect();
            assert_eq!(keys, expected_keys, "scenario {scenario} quota keys");

            for key in &expected_keys {
                let bucket = &ctx.payload.quota[*key];
                assert!(bucket.remaining_fraction.is_some(), "{scenario} {key}");
                assert!(bucket.reset_in_seconds.is_some(), "{scenario} {key}");
                assert_eq!(bucket.disabled, Some(false), "{scenario} {key}");
            }

            let g5h = ctx.payload.quota["gemini-5h"].reset_in_seconds.unwrap();
            let gw = ctx.payload.quota["gemini-weekly"].reset_in_seconds.unwrap();
            let t5h = ctx.payload.quota["3p-5h"].reset_in_seconds.unwrap();
            let tw = ctx.payload.quota["3p-weekly"].reset_in_seconds.unwrap();
            assert!(g5h < gw, "{scenario} gemini 5h timer should be < weekly");
            assert!(t5h < tw, "{scenario} 3p 5h timer should be < weekly");
        }

        // Verify Google Gemini model lineup, 1 MiB context window, and gemini-5h quota values.
        let expected_models_and_quota = [
            (
                MockScenario::Idle,
                "gemini-helium",
                "Gemini Helium",
                "low",
                0.92,
                16_200,
            ),
            (
                MockScenario::Working,
                "gemini-neon",
                "Gemini Neon",
                "high",
                0.84,
                11_700,
            ),
            (
                MockScenario::ToolConfirm,
                "gemini-carbon",
                "Gemini Carbon",
                "medium",
                0.74,
                9_900,
            ),
            (
                MockScenario::HighContext,
                "gemini-neon",
                "Gemini Neon",
                "xhigh",
                0.24, // Warning headroom
                4_800,
            ),
            (
                MockScenario::Error,
                "gemini-carbon",
                "Gemini Carbon",
                "high",
                0.05, // Critical headroom
                1_080,
            ),
        ];

        for (scenario, exp_id, exp_name, exp_effort, exp_5h_frac, exp_5h_reset) in
            expected_models_and_quota
        {
            let ctx = scenario.build_context();
            let model = ctx.payload.model.as_ref().unwrap();
            assert_eq!(model.id.as_deref(), Some(exp_id), "{scenario} model.id");
            assert_eq!(
                model.display_name.as_deref(),
                Some(exp_name),
                "{scenario} model.display_name"
            );
            assert_eq!(
                model.effort.as_deref(),
                Some(exp_effort),
                "{scenario} model.effort"
            );
            assert_eq!(
                ctx.payload
                    .context_window
                    .as_ref()
                    .and_then(|cw| cw.context_window_size),
                Some(1_048_576),
                "{scenario} context_window_size"
            );
            let g_5h = &ctx.payload.quota["gemini-5h"];
            assert_eq!(
                g_5h.remaining_fraction,
                Some(exp_5h_frac),
                "{scenario} gemini-5h remaining_fraction"
            );
            assert_eq!(
                g_5h.reset_in_seconds,
                Some(exp_5h_reset),
                "{scenario} gemini-5h reset_in_seconds"
            );
        }
    }
}
