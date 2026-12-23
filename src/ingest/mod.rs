//! Data ingestion, stdin JSON adapter, line-1 transcript peek, collectors, and TTL cache (Wave 3).

pub mod cache;
pub mod context;
pub mod demand;
pub mod git;
pub mod memory;
pub mod payload;
pub mod subagents;
pub mod transcript;

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::config::Config;

pub use cache::{
    CacheLookup, CachePolicy, DiskCache, cache_key_filename, resolve_cache_dir,
    resolve_cache_dir_with_env,
};
pub use context::{
    Collector, CollectorInput, GitCoreInfo, GitInfo, GitRemoteEndpoint, GitRemoteInfo,
    GitWorktreeInfo, MemoryInfo, RenderContext, TranscriptStart,
};
pub use demand::{DataDemand, GitEligibility, RenderTarget, check_git_eligibility};
pub use git::{
    CommandError, CommandOutput, DEFAULT_GIT_TIMEOUT_MS, MAX_COMMAND_OUTPUT_BYTES, RevParseInfo,
    collect_git_core, collect_git_core_with_program, collect_git_remote,
    collect_git_remote_with_program, collect_git_worktree, collect_git_worktree_with_program,
    parse_diff_shortstat, parse_remote_config, parse_remote_url, parse_rev_parse,
    parse_status_porcelain_v2, parse_worktree_list_porcelain, run_command_with_timeout,
    run_git_command,
};
pub use memory::{MemoryProvider, SysinfoMemoryProvider, collect_memory, collect_memory_with};
pub use payload::{
    AgentPayload, ContextWindowPayload, CostPayload, CurrentUsagePayload, ModelPayload,
    PayloadDecodeResult, PayloadDecodeStatus, QuotaBucketPayload, SandboxObjectPayload,
    SandboxPayload, StdinPayload, SubagentPayload, VcsPayload, VimPayload, WorkspacePayload,
    decode_stdin_payload,
};
pub use subagents::{
    COLLECTOR_ID_SUBAGENTS_TRACKER, SubagentsTrackerSnapshot, SubagentsTrackerState,
    advance_subagents_tracker, is_subagent_active, resolve_subagents_scope_key,
    stateless_subagents_snapshot,
};
pub use transcript::{MAX_LINE1_BYTES, parse_rfc3339_to_epoch_ms, peek_transcript_start};

const COLLECTOR_ID_GIT_CORE: &str = "git_core";
const COLLECTOR_ID_GIT_CORE_DIFF: &str = "git_core_diff";
const COLLECTOR_ID_GIT_WORKTREE: &str = "git_worktree";
const COLLECTOR_ID_GIT_REMOTE: &str = "git_remote";

/// Configuration options controlling ingestion pipeline execution, caching, and extensions.
#[derive(Clone)]
pub struct IngestOptions<'a> {
    /// Custom disk cache root directory (`None` uses [`resolve_cache_dir()`]).
    pub cache_dir: Option<PathBuf>,
    /// Positive and negative TTL policy applied to cached Git collectors.
    pub cache_policy: CachePolicy,
    /// Wall-clock timeout budget applied to each Git collector invocation.
    pub git_timeout: Duration,
    /// Injectable evaluation timestamp in UTC Unix milliseconds (`None` reads system clock).
    pub now_epoch_ms: Option<u64>,
    /// Additional collector demands merged on top of config-derived demand.
    pub extra_demand: DataDemand,
    /// Registered v2 [`Collector`] implementations invoked when their ID is demanded.
    pub collectors: Vec<&'a dyn Collector>,
    /// Optional injectable [`MemoryProvider`] for deterministic offline `D5` tests.
    pub memory_provider: Option<&'a dyn MemoryProvider>,
    /// Optional `git` executable path/name override (defaults to `"git"`).
    pub git_program: Option<String>,
    /// When `true`, reads existing cache entries but never creates directories or writes cache files.
    pub read_only_cache: bool,
}

impl Default for IngestOptions<'_> {
    fn default() -> Self {
        Self {
            cache_dir: None,
            cache_policy: CachePolicy::default(),
            git_timeout: Duration::from_millis(DEFAULT_GIT_TIMEOUT_MS),
            now_epoch_ms: None,
            extra_demand: DataDemand::default(),
            collectors: Vec::new(),
            memory_provider: None,
            git_program: None,
            read_only_cache: false,
        }
    }
}

impl fmt::Debug for IngestOptions<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let collector_ids: Vec<&'static str> = self.collectors.iter().map(|c| c.id()).collect();
        f.debug_struct("IngestOptions")
            .field("cache_dir", &self.cache_dir)
            .field("cache_policy", &self.cache_policy)
            .field("git_timeout", &self.git_timeout)
            .field("now_epoch_ms", &self.now_epoch_ms)
            .field("extra_demand", &self.extra_demand)
            .field("collectors", &collector_ids)
            .field("has_memory_provider", &self.memory_provider.is_some())
            .field("git_program", &self.git_program)
            .finish()
    }
}

/// Decodes raw `stdin` JSON bytes and executes the full demand-driven ingestion pipeline.
///
/// Only collectors demanded by `(config, target)` merged with `options.extra_demand` are
/// executed. Fresh positive and negative cache hits in [`DiskCache`] short-circuit Git
/// subprocesses, while cold collectors run concurrently using [`std::thread::scope`].
#[must_use]
pub fn ingest_from_bytes(
    raw: &[u8],
    config: &Config,
    target: RenderTarget,
    options: &IngestOptions<'_>,
) -> RenderContext {
    let decode_result = decode_stdin_payload(raw);
    ingest_payload(decode_result, config, target, options)
}

/// Executes the demand-driven ingestion pipeline from a pre-decoded [`PayloadDecodeResult`].
#[must_use]
pub fn ingest_payload(
    decode_result: PayloadDecodeResult,
    config: &Config,
    target: RenderTarget,
    options: &IngestOptions<'_>,
) -> RenderContext {
    let now_epoch_ms = options.now_epoch_ms.unwrap_or_else(current_epoch_ms);
    let mut ctx = RenderContext::from_decode_result(decode_result, now_epoch_ms);

    let mut demand = DataDemand::from_config(config, target);
    demand.merge(&options.extra_demand);

    let cache = match &options.cache_dir {
        Some(dir) => DiskCache::new(dir),
        None => DiskCache::from_env(),
    };

    let eligibility = check_git_eligibility(&ctx.payload);
    let git_target = if demand.needs_any_git() && eligibility.is_git() {
        ctx.payload
            .effective_cwd()
            .map(|cwd| (cwd.to_owned(), git_cache_scope_key(&eligibility, cwd)))
    } else {
        None
    };

    let want_c1 = demand.git_core || demand.git_diff_stats;
    let c1_cache_id = if demand.git_diff_stats {
        COLLECTOR_ID_GIT_CORE_DIFF
    } else {
        COLLECTOR_ID_GIT_CORE
    };

    let mut cached_core: Option<GitCoreInfo> = None;
    let mut cached_worktree: Option<GitWorktreeInfo> = None;
    let mut cached_remote: Option<GitRemoteInfo> = None;

    let mut run_c1 = false;
    let mut run_c2 = false;
    let mut run_c3 = false;

    if let Some((_, scope_key)) = &git_target {
        if want_c1 {
            match cache.get::<GitCoreInfo>(c1_cache_id, scope_key, now_epoch_ms) {
                CacheLookup::Hit(info) => cached_core = Some(info),
                CacheLookup::NegativeHit => {}
                CacheLookup::Miss => run_c1 = true,
            }
        }
        if demand.git_worktree {
            match cache.get::<GitWorktreeInfo>(COLLECTOR_ID_GIT_WORKTREE, scope_key, now_epoch_ms) {
                CacheLookup::Hit(info) => cached_worktree = Some(info),
                CacheLookup::NegativeHit => {}
                CacheLookup::Miss => run_c2 = true,
            }
        }
        if demand.git_remote {
            match cache.get::<GitRemoteInfo>(COLLECTOR_ID_GIT_REMOTE, scope_key, now_epoch_ms) {
                CacheLookup::Hit(info) => cached_remote = Some(info),
                CacheLookup::NegativeHit => {}
                CacheLookup::Miss => run_c3 = true,
            }
        }
    }

    let git_program = options.git_program.as_deref().unwrap_or("git");
    let git_cwd = git_target.as_ref().map(|(cwd, _)| Path::new(cwd));
    let transcript_path = ctx
        .payload
        .transcript_path
        .as_deref()
        .filter(|p| !p.trim().is_empty())
        .map(Path::new);

    let mut cold_core: Option<Result<GitCoreInfo, CommandError>> = None;
    let mut cold_worktree: Option<Result<GitWorktreeInfo, CommandError>> = None;
    let mut cold_remote: Option<Result<GitRemoteInfo, CommandError>> = None;
    let mut cold_transcript: Option<TranscriptStart> = None;
    let mut cold_memory: Option<Option<MemoryInfo>> = None;

    let has_cold_work = run_c1 || run_c2 || run_c3 || demand.transcript_start || demand.memory;

    if has_cold_work {
        std::thread::scope(|scope| {
            let c1_handle = if run_c1 {
                git_cwd.map(|cwd| {
                    let include_diff = demand.git_diff_stats;
                    let timeout = options.git_timeout;
                    scope.spawn(move || {
                        collect_git_core_with_program(git_program, cwd, include_diff, timeout)
                    })
                })
            } else {
                None
            };

            let c2_handle = if run_c2 {
                git_cwd.map(|cwd| {
                    let timeout = options.git_timeout;
                    scope
                        .spawn(move || collect_git_worktree_with_program(git_program, cwd, timeout))
                })
            } else {
                None
            };

            let c3_handle = if run_c3 {
                git_cwd.map(|cwd| {
                    let timeout = options.git_timeout;
                    scope.spawn(move || collect_git_remote_with_program(git_program, cwd, timeout))
                })
            } else {
                None
            };

            let b1_handle = demand
                .transcript_start
                .then(|| scope.spawn(move || peek_transcript_start(transcript_path)));

            let d5_handle = if demand.memory && options.memory_provider.is_none() {
                Some(scope.spawn(collect_memory))
            } else {
                None
            };

            if demand.memory
                && let Some(provider) = options.memory_provider
            {
                cold_memory = Some(collect_memory_with(provider));
            }

            if let Some(handle) = c1_handle {
                cold_core =
                    Some(handle.join().unwrap_or_else(|_| {
                        Err(CommandError::Io("C1 worker panicked".to_owned()))
                    }));
            }
            if let Some(handle) = c2_handle {
                cold_worktree =
                    Some(handle.join().unwrap_or_else(|_| {
                        Err(CommandError::Io("C2 worker panicked".to_owned()))
                    }));
            }
            if let Some(handle) = c3_handle {
                cold_remote =
                    Some(handle.join().unwrap_or_else(|_| {
                        Err(CommandError::Io("C3 worker panicked".to_owned()))
                    }));
            }
            if let Some(handle) = b1_handle {
                cold_transcript =
                    Some(handle.join().unwrap_or_else(|_| TranscriptStart::Invalid {
                        reason: "transcript collector panicked".to_owned(),
                    }));
            }
            if let Some(handle) = d5_handle {
                cold_memory = Some(handle.join().unwrap_or(None));
            }
        });
    }

    if let Some((_, scope_key)) = &git_target {
        if let Some(res) = cold_core {
            match res {
                Ok(info) => {
                    if !options.read_only_cache {
                        let _ = cache.put_ok(
                            c1_cache_id,
                            scope_key,
                            &info,
                            now_epoch_ms,
                            options.cache_policy.git_core_ttl_ms,
                        );
                    }
                    cached_core = Some(info);
                }
                Err(_) => {
                    if !options.read_only_cache {
                        let _ = cache.put_negative(
                            c1_cache_id,
                            scope_key,
                            now_epoch_ms,
                            options.cache_policy.negative_ttl_ms,
                        );
                    }
                }
            }
        }
        if let Some(res) = cold_worktree {
            match res {
                Ok(info) => {
                    if !options.read_only_cache {
                        let _ = cache.put_ok(
                            COLLECTOR_ID_GIT_WORKTREE,
                            scope_key,
                            &info,
                            now_epoch_ms,
                            options.cache_policy.git_worktree_ttl_ms,
                        );
                    }
                    cached_worktree = Some(info);
                }
                Err(_) => {
                    if !options.read_only_cache {
                        let _ = cache.put_negative(
                            COLLECTOR_ID_GIT_WORKTREE,
                            scope_key,
                            now_epoch_ms,
                            options.cache_policy.negative_ttl_ms,
                        );
                    }
                }
            }
        }
        if let Some(res) = cold_remote {
            match res {
                Ok(info) => {
                    if !options.read_only_cache {
                        let _ = cache.put_ok(
                            COLLECTOR_ID_GIT_REMOTE,
                            scope_key,
                            &info,
                            now_epoch_ms,
                            options.cache_policy.git_remote_ttl_ms,
                        );
                    }
                    cached_remote = Some(info);
                }
                Err(_) => {
                    if !options.read_only_cache {
                        let _ = cache.put_negative(
                            COLLECTOR_ID_GIT_REMOTE,
                            scope_key,
                            now_epoch_ms,
                            options.cache_policy.negative_ttl_ms,
                        );
                    }
                }
            }
        }
    }

    if cached_core.is_some() || cached_worktree.is_some() || cached_remote.is_some() {
        ctx.git = Some(GitInfo {
            core: cached_core,
            worktree: cached_worktree,
            remote: cached_remote,
        });
    }

    if let Some(ts) = cold_transcript {
        ctx.transcript_start = ts;
    }

    if let Some(mem) = cold_memory {
        ctx.memory = mem;
    }

    if demand.subagents_tracker {
        let snapshot = if let Some(scope_key) = resolve_subagents_scope_key(&ctx.payload) {
            let prev_state = match cache.get::<SubagentsTrackerState>(
                COLLECTOR_ID_SUBAGENTS_TRACKER,
                scope_key,
                now_epoch_ms,
            ) {
                CacheLookup::Hit(state) => Some(state),
                CacheLookup::NegativeHit | CacheLookup::Miss => None,
            };
            let (next_state, snapshot) =
                advance_subagents_tracker(prev_state, &ctx.payload.subagents);
            if !options.read_only_cache {
                let _ = cache.put_ok(
                    COLLECTOR_ID_SUBAGENTS_TRACKER,
                    scope_key,
                    &next_state,
                    now_epoch_ms,
                    options.cache_policy.subagents_tracker_ttl_ms,
                );
            }
            snapshot
        } else {
            stateless_subagents_snapshot(&ctx.payload.subagents)
        };
        ctx.subagents_tracker = Some(snapshot);
    }

    for collector in &options.collectors {
        if demand.custom_collectors.contains(collector.id()) {
            ctx.collect_extension(*collector);
        }
    }

    ctx
}

fn git_cache_scope_key(eligibility: &GitEligibility, cwd: &str) -> String {
    let candidate = match eligibility {
        GitEligibility::DetectedGitRoot(root) => root.as_path(),
        _ => Path::new(cwd),
    };
    std::fs::canonicalize(candidate)
        .unwrap_or_else(|_| candidate.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

fn current_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| u64::try_from(duration.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    use serde_json::{Value, json};

    use super::*;
    use crate::config::{LineConfig, TitleConfig, WidgetInstance, widget_ids};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock after epoch")
            .as_nanos();
        let seq = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "agy-ingest-pipeline-{label}-{}-{nanos}-{seq}",
            std::process::id()
        ))
    }

    struct StubMemory(Option<(u64, u64, u64)>);

    impl MemoryProvider for StubMemory {
        fn read_memory(&self) -> Option<(u64, u64, u64)> {
            self.0
        }
    }

    struct StubExtension {
        id: &'static str,
    }

    impl Collector for StubExtension {
        fn id(&self) -> &'static str {
            self.id
        }

        fn collect(&self, input: &CollectorInput<'_>) -> Option<Value> {
            Some(json!({
                "cwd": input.effective_cwd,
                "now": input.now_epoch_ms,
                "git_root": input.git_repo_root,
            }))
        }
    }

    #[test]
    fn empty_and_malformed_inputs_never_panic_and_skip_git_in_title_mode() {
        let cache_dir = unique_temp_dir("empty-malformed");
        let config = Config {
            lines: vec![LineConfig {
                widgets: vec![
                    WidgetInstance::new(widget_ids::GIT_STATUS),
                    WidgetInstance::new(widget_ids::MEMORY),
                ],
                ..LineConfig::default()
            }],
            title: TitleConfig {
                widgets: vec![WidgetInstance::new(widget_ids::MODEL)],
                ..TitleConfig::default()
            },
            ..Config::default()
        };

        let stub_mem = StubMemory(Some((1_000, 500, 500)));
        let options = IngestOptions {
            cache_dir: Some(cache_dir.clone()),
            now_epoch_ms: Some(1_700_000_000_000),
            memory_provider: Some(&stub_mem),
            git_program: Some("/nonexistent-git-binary".to_owned()),
            ..IngestOptions::default()
        };

        let empty_ctx = ingest_from_bytes(b"   ", &config, RenderTarget::Title, &options);
        assert_eq!(empty_ctx.payload_status, PayloadDecodeStatus::EmptyInput);
        assert!(empty_ctx.git.is_none());
        assert!(empty_ctx.memory.is_none());
        assert_eq!(empty_ctx.transcript_start, TranscriptStart::Pending);

        let bad_ctx = ingest_from_bytes(b"{not-json", &config, RenderTarget::StatusLine, &options);
        assert!(matches!(
            bad_ctx.payload_status,
            PayloadDecodeStatus::Malformed { .. }
        ));
        assert!(bad_ctx.git.is_none());
        // Memory WAS demanded on StatusLine even though stdin failed to decode.
        assert_eq!(
            bad_ctx.memory,
            Some(MemoryInfo {
                total_bytes: 1_000,
                used_bytes: 500,
                available_bytes: 500,
                used_percentage: 50.0,
            })
        );

        let _ = fs::remove_dir_all(&cache_dir);
    }

    #[test]
    fn negative_cache_hit_and_custom_collector_execution_work_without_spawning_git() {
        let root = unique_temp_dir("neg-cache-ext");
        let repo_dir = root.join("repo");
        let cache_dir = root.join("cache");
        fs::create_dir_all(repo_dir.join(".git")).unwrap();

        let config = Config {
            lines: vec![LineConfig {
                widgets: vec![WidgetInstance::new(widget_ids::GIT_STATUS)],
                ..LineConfig::default()
            }],
            ..Config::default()
        };

        let payload_bytes = serde_json::to_vec(&json!({
            "cwd": repo_dir.to_string_lossy(),
            "vcs": { "type": "git" }
        }))
        .unwrap();

        let ext = StubExtension { id: "pr_status" };
        let other = StubExtension { id: "unused" };
        let options = IngestOptions {
            cache_dir: Some(cache_dir.clone()),
            now_epoch_ms: Some(1_700_000_000_000),
            extra_demand: DataDemand {
                custom_collectors: BTreeSet::from(["pr_status".to_owned()]),
                ..DataDemand::default()
            },
            collectors: vec![&ext, &other],
            git_program: Some("/nonexistent-git-binary-for-neg-test".to_owned()),
            ..IngestOptions::default()
        };

        // First call fails to spawn git -> writes negative cache entry for git_core_diff.
        let first = ingest_from_bytes(&payload_bytes, &config, RenderTarget::StatusLine, &options);
        assert!(first.git.is_none());
        assert_eq!(
            first.extension("pr_status"),
            Some(&json!({
                "cwd": repo_dir.to_string_lossy(),
                "now": 1_700_000_000_000_u64,
                "git_root": Value::Null,
            }))
        );
        assert!(first.extension("unused").is_none());

        let scope = git_cache_scope_key(&GitEligibility::ExplicitGit, &repo_dir.to_string_lossy());
        let cache = DiskCache::new(&cache_dir);
        assert_eq!(
            cache.get::<GitCoreInfo>(COLLECTOR_ID_GIT_CORE_DIFF, &scope, 1_700_000_001_000),
            CacheLookup::NegativeHit
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn warm_cache_serves_git_without_spawning_binary() {
        let root = unique_temp_dir("warm-cache");
        let repo_dir = root.join("repo");
        let cache_dir = root.join("cache");
        fs::create_dir_all(repo_dir.join(".git")).unwrap();

        let canonical_repo = fs::canonicalize(&repo_dir)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let cache = DiskCache::new(&cache_dir);
        let t0 = 1_700_000_000_000_u64;
        let expected_core = GitCoreInfo {
            repo_root: canonical_repo.clone(),
            branch: Some("feat/warm".to_owned()),
            short_sha: Some("1234567".to_owned()),
            is_dirty: true,
            staged_count: 2,
            insertions: Some(10),
            deletions: Some(3),
            ..GitCoreInfo::default()
        };
        cache
            .put_ok(
                COLLECTOR_ID_GIT_CORE_DIFF,
                &canonical_repo,
                &expected_core,
                t0,
                2_000,
            )
            .unwrap();

        let config = Config {
            lines: vec![LineConfig {
                widgets: vec![WidgetInstance::new(widget_ids::GIT_STATUS)],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        let payload = serde_json::to_vec(&json!({ "cwd": repo_dir.to_string_lossy() })).unwrap();
        let ext = StubExtension { id: "ci_check" };
        let options = IngestOptions {
            cache_dir: Some(cache_dir.clone()),
            now_epoch_ms: Some(t0 + 500),
            extra_demand: DataDemand {
                custom_collectors: BTreeSet::from(["ci_check".to_owned()]),
                ..DataDemand::default()
            },
            collectors: vec![&ext],
            git_program: Some("/nonexistent-git-must-not-run".to_owned()),
            ..IngestOptions::default()
        };

        let ctx = ingest_from_bytes(&payload, &config, RenderTarget::StatusLine, &options);
        assert_eq!(
            ctx.git.as_ref().and_then(|g| g.core.as_ref()),
            Some(&expected_core)
        );
        assert_eq!(
            ctx.extension("ci_check"),
            Some(&json!({
                "cwd": repo_dir.to_string_lossy(),
                "now": t0 + 500,
                "git_root": canonical_repo,
            }))
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn subagents_tracker_is_demand_gated_and_persists_per_session() {
        let cache_dir = unique_temp_dir("subagents-tracker");
        let payload = serde_json::to_vec(&json!({
            "conversation_id": "conv-unit-1",
            "session_id": "sess-unit-1",
            "subagents": [
                { "id": "s1", "state": "WORKING" },
                { "id": "s2", "state": "RUNNING" }
            ]
        }))
        .unwrap();

        let no_subagents_cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![WidgetInstance::new(widget_ids::MODEL)],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        let t0 = 1_700_000_000_000_u64;
        let skipped = ingest_from_bytes(
            &payload,
            &no_subagents_cfg,
            RenderTarget::StatusLine,
            &IngestOptions {
                cache_dir: Some(cache_dir.clone()),
                now_epoch_ms: Some(t0),
                ..IngestOptions::default()
            },
        );
        assert!(skipped.subagents_tracker.is_none());
        assert!(!cache_dir.exists());

        let subagents_cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![WidgetInstance::new(widget_ids::SUBAGENTS)],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        let tracked = ingest_from_bytes(
            &payload,
            &subagents_cfg,
            RenderTarget::StatusLine,
            &IngestOptions {
                cache_dir: Some(cache_dir.clone()),
                now_epoch_ms: Some(t0),
                ..IngestOptions::default()
            },
        );
        assert_eq!(
            tracked.subagents_tracker,
            Some(SubagentsTrackerSnapshot {
                active: 2,
                total: 2,
                stale: 0,
            })
        );

        let cache = DiskCache::new(&cache_dir);
        assert!(matches!(
            cache.get::<SubagentsTrackerState>(COLLECTOR_ID_SUBAGENTS_TRACKER, "conv-unit-1", t0),
            CacheLookup::Hit(_)
        ));

        let _ = fs::remove_dir_all(&cache_dir);
    }
}
