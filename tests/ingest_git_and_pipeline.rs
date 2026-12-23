mod harness;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use agy_statusline::config::{Config, LineConfig, TitleConfig, WidgetInstance, widget_ids};
use agy_statusline::ingest::{
    COLLECTOR_ID_SUBAGENTS_TRACKER, CachePolicy, Collector, CollectorInput, DataDemand, DiskCache,
    IngestOptions, MemoryInfo, MemoryProvider, RenderTarget, SubagentsTrackerSnapshot,
    SubagentsTrackerState, TranscriptStart, collect_git_core, collect_git_remote,
    collect_git_worktree, ingest_from_bytes,
};
use serde_json::{Value, json};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock after epoch")
            .as_nanos();
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy-statusline-phase3-{label}-{}-{nanos}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_git(cwd: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .output()
        .unwrap_or_else(|err| panic!("failed to run git {args:?} in {cwd:?}: {err}"));
    assert!(
        out.status.success(),
        "git {:?} in {:?} failed (status {:?}):\nstdout: {}\nstderr: {}",
        args,
        cwd,
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn git_init_main(repo: &Path) {
    fs::create_dir_all(repo).expect("create repo dir");
    run_git(repo, &["init"]);
    run_git(repo, &["symbolic-ref", "HEAD", "refs/heads/main"]);
}

fn assert_same_canonical_path(actual: &str, expected: &Path) {
    assert_eq!(
        fs::canonicalize(actual)
            .unwrap_or_else(|err| panic!("canonicalize actual path `{actual}`: {err}")),
        fs::canonicalize(expected).unwrap_or_else(|err| panic!(
            "canonicalize expected path `{}`: {err}",
            expected.display()
        ))
    );
}

fn git_commit_all(repo: &Path, message: &str) {
    run_git(repo, &["add", "-A"]);
    run_git(
        repo,
        &[
            "-c",
            "user.name=Test User",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-m",
            message,
        ],
    );
}

fn full_statusline_config(diff_stats: bool) -> Config {
    let mut git_status = WidgetInstance::new(widget_ids::GIT_STATUS);
    if !diff_stats {
        git_status
            .options
            .insert("show_diff_stats".to_owned(), json!(false));
    }

    Config {
        lines: vec![LineConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::SESSION_CLOCK),
                git_status,
                WidgetInstance::new(widget_ids::GIT_WORKTREE),
                WidgetInstance::new(widget_ids::GIT_REMOTE),
                WidgetInstance::new(widget_ids::MEMORY),
            ],
            ..LineConfig::default()
        }],
        title: TitleConfig {
            widgets: vec![WidgetInstance::new(widget_ids::MODEL)],
            ..TitleConfig::default()
        },
        ..Config::default()
    }
}

struct StubMemory(Option<(u64, u64, u64)>);

impl MemoryProvider for StubMemory {
    fn read_memory(&self) -> Option<(u64, u64, u64)> {
        self.0
    }
}

struct TestExtension {
    id: &'static str,
}

impl Collector for TestExtension {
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
fn real_unborn_repo_collects_c1_cleanly_with_staged_and_untracked_changes() {
    let root = TempDirGuard::new("unborn");
    let repo = root.path().join("repo");
    git_init_main(&repo);

    // Clean unborn repo before first file/commit.
    let clean = collect_git_core(&repo, true, Duration::from_secs(2))
        .expect("clean unborn repo should succeed");
    assert_same_canonical_path(&clean.repo_root, &repo);
    assert_eq!(clean.branch.as_deref(), Some("main"));
    assert!(!clean.detached);
    assert_eq!(clean.head_sha, None);
    assert_eq!(clean.short_sha, None);
    assert!(!clean.is_dirty);
    assert_eq!(clean.insertions, Some(0));
    assert_eq!(clean.deletions, Some(0));

    // Stage one file (2 lines) and leave one untracked file.
    fs::write(repo.join("staged.txt"), "line1\nline2\n").unwrap();
    run_git(&repo, &["add", "staged.txt"]);
    fs::write(repo.join("untracked.txt"), "hello\n").unwrap();

    let dirty = collect_git_core(&repo, true, Duration::from_secs(2))
        .expect("dirty unborn repo should succeed");
    assert_eq!(dirty.branch.as_deref(), Some("main"));
    assert_eq!(dirty.head_sha, None);
    assert_eq!(dirty.short_sha, None);
    assert!(dirty.is_dirty);
    assert_eq!(dirty.staged_count, 1);
    assert_eq!(dirty.untracked_count, 1);
    assert_eq!(dirty.unstaged_count, 0);
    assert_eq!(dirty.insertions, Some(2));
    assert_eq!(dirty.deletions, Some(0));
}

#[test]
fn real_repo_collects_staged_unstaged_untracked_stash_ahead_behind_diff_stats_and_conflicts() {
    let root = TempDirGuard::new("c1-full");
    let remote_bare = root.path().join("remote.git");
    let peer_repo = root.path().join("peer");
    let repo = root.path().join("local");

    fs::create_dir_all(&remote_bare).unwrap();
    run_git(&remote_bare, &["init", "--bare"]);

    git_init_main(&repo);
    fs::write(repo.join("base.txt"), "one\ntwo\nthree\n").unwrap();
    fs::write(repo.join("conflict.txt"), "initial\n").unwrap();
    git_commit_all(&repo, "initial commit");
    run_git(
        &repo,
        &["remote", "add", "origin", remote_bare.to_str().unwrap()],
    );
    run_git(&repo, &["push", "-u", "origin", "main"]);

    // Create a peer clone that pushes 1 commit ahead to remote so local is 1 behind.
    run_git(
        root.path(),
        &[
            "clone",
            remote_bare.to_str().unwrap(),
            peer_repo.to_str().unwrap(),
        ],
    );
    run_git(&peer_repo, &["checkout", "main"]);
    fs::write(peer_repo.join("peer.txt"), "from peer\n").unwrap();
    git_commit_all(&peer_repo, "peer commit");
    run_git(&peer_repo, &["push", "origin", "main"]);

    // Fetch in local repo and add 2 local commits ahead (ahead=2, behind=1).
    run_git(&repo, &["fetch", "origin"]);
    fs::write(repo.join("local1.txt"), "a\n").unwrap();
    git_commit_all(&repo, "local commit 1");
    fs::write(repo.join("local2.txt"), "b\n").unwrap();
    git_commit_all(&repo, "local commit 2");

    // Create 1 stash entry.
    fs::write(repo.join("base.txt"), "stashed\n").unwrap();
    run_git(
        &repo,
        &[
            "-c",
            "user.name=Test User",
            "-c",
            "user.email=test@example.com",
            "stash",
            "push",
            "-m",
            "wip",
        ],
    );

    // Create 1 staged change (+2/-1), 1 unstaged change (+1/-0), and 1 untracked file.
    fs::write(repo.join("staged.txt"), "s1\ns2\n").unwrap();
    run_git(&repo, &["add", "staged.txt"]);
    fs::write(repo.join("base.txt"), "one\ntwo\nthree\nfour\n").unwrap();
    fs::write(repo.join("untracked.txt"), "untracked\n").unwrap();

    let c1 = collect_git_core(&repo, true, Duration::from_secs(2))
        .expect("full C1 collection should succeed");
    assert_eq!(c1.branch.as_deref(), Some("main"));
    assert!(!c1.detached);
    assert!(c1.head_sha.as_ref().is_some_and(|s| s.len() == 40));
    assert!(c1.short_sha.as_ref().is_some_and(|s| s.len() == 7));
    assert_eq!(c1.upstream.as_deref(), Some("origin/main"));
    assert_eq!(c1.ahead, 2);
    assert_eq!(c1.behind, 1);
    assert_eq!(c1.stash_count, 1);
    assert_eq!(c1.staged_count, 1);
    assert_eq!(c1.unstaged_count, 1);
    assert_eq!(c1.untracked_count, 1);
    assert_eq!(c1.conflict_count, 0);
    assert!(c1.is_dirty);
    assert_eq!(c1.insertions, Some(3));
    assert_eq!(c1.deletions, Some(0));

    // When diff_stats is false, insertions/deletions must be None.
    let c1_no_diff = collect_git_core(&repo, false, Duration::from_secs(2))
        .expect("C1 without diff stats should succeed");
    assert_eq!(c1_no_diff.insertions, None);
    assert_eq!(c1_no_diff.deletions, None);

    // Now test merge conflict counting in a dedicated clean branch merge.
    let conflict_repo = root.path().join("conflict-repo");
    git_init_main(&conflict_repo);
    fs::write(conflict_repo.join("shared.txt"), "base\n").unwrap();
    git_commit_all(&conflict_repo, "base");
    run_git(&conflict_repo, &["checkout", "-b", "side"]);
    fs::write(conflict_repo.join("shared.txt"), "side\n").unwrap();
    git_commit_all(&conflict_repo, "side change");
    run_git(&conflict_repo, &["checkout", "main"]);
    fs::write(conflict_repo.join("shared.txt"), "main\n").unwrap();
    git_commit_all(&conflict_repo, "main change");

    let merge_out = Command::new("git")
        .args([
            "-c",
            "user.name=Test User",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "merge",
            "side",
        ])
        .current_dir(&conflict_repo)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .output()
        .expect("run conflicting merge");
    assert_eq!(
        merge_out.status.code(),
        Some(1),
        "merge must exit 1 with a conflict:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&merge_out.stdout),
        String::from_utf8_lossy(&merge_out.stderr)
    );

    let conflicted = collect_git_core(&conflict_repo, false, Duration::from_secs(2))
        .expect("C1 on conflicted repo should succeed");
    assert_eq!(conflicted.conflict_count, 1);
    assert!(conflicted.is_dirty);
}

#[test]
fn real_linked_worktree_c2_and_remotes_c3_work_accurately() {
    let root = TempDirGuard::new("c2-c3");
    let main_repo = root.path().join("main-repo");
    let linked_wt = root.path().join("feat-worktree");

    git_init_main(&main_repo);
    fs::write(main_repo.join("README.md"), "# demo\n").unwrap();
    git_commit_all(&main_repo, "init");

    run_git(
        &main_repo,
        &[
            "worktree",
            "add",
            linked_wt.to_str().unwrap(),
            "-b",
            "feat/wt",
        ],
    );

    let wt_from_main =
        collect_git_worktree(&main_repo, Duration::from_secs(2)).expect("C2 on main repo");
    assert!(!wt_from_main.is_linked_worktree);
    assert_eq!(wt_from_main.worktree_name.as_deref(), Some("main-repo"));
    assert_same_canonical_path(
        wt_from_main
            .main_worktree_path
            .as_deref()
            .expect("main worktree path"),
        &main_repo,
    );
    assert_eq!(wt_from_main.worktree_count, 2);

    let wt_from_linked =
        collect_git_worktree(&linked_wt, Duration::from_secs(2)).expect("C2 on linked worktree");
    assert!(wt_from_linked.is_linked_worktree);
    assert_eq!(
        wt_from_linked.worktree_name.as_deref(),
        Some("feat-worktree")
    );
    assert_same_canonical_path(
        wt_from_linked
            .main_worktree_path
            .as_deref()
            .expect("linked main worktree path"),
        &main_repo,
    );
    assert_eq!(wt_from_linked.worktree_count, 2);

    // Local repo with zero remotes must succeed with empty GitRemoteInfo (exit code 1 handled).
    let no_remotes =
        collect_git_remote(&main_repo, Duration::from_secs(2)).expect("C3 with no remotes");
    assert_eq!(no_remotes.origin, None);
    assert_eq!(no_remotes.upstream, None);
    assert!(!no_remotes.is_fork);

    // Configure origin (SSH) + upstream (HTTPS) fork topology.
    run_git(
        &main_repo,
        &[
            "remote",
            "add",
            "origin",
            "git@github.com:alice/agy-statusline.git",
        ],
    );
    run_git(
        &main_repo,
        &[
            "remote",
            "add",
            "upstream",
            "https://github.com/org/agy-statusline.git",
        ],
    );

    let remotes = collect_git_remote(&main_repo, Duration::from_secs(2)).expect("C3 fork");
    assert!(remotes.is_fork);
    let origin = remotes.origin.expect("origin endpoint");
    assert_eq!(origin.host.as_deref(), Some("github.com"));
    assert_eq!(origin.owner.as_deref(), Some("alice"));
    assert_eq!(origin.repo.as_deref(), Some("agy-statusline"));
    assert_eq!(
        origin.web_url.as_deref(),
        Some("https://github.com/alice/agy-statusline")
    );

    let upstream = remotes.upstream.expect("upstream endpoint");
    assert_eq!(upstream.host.as_deref(), Some("github.com"));
    assert_eq!(upstream.owner.as_deref(), Some("org"));
    assert_eq!(upstream.repo.as_deref(), Some("agy-statusline"));
    assert_eq!(
        upstream.web_url.as_deref(),
        Some("https://github.com/org/agy-statusline")
    );
}

#[test]
fn pipeline_warm_cache_title_isolation_non_git_gating_b1_d5_and_extensions() {
    let root = TempDirGuard::new("pipeline-e2e");
    let repo = root.path().join("repo");
    let cache_dir = root.path().join("cache");

    git_init_main(&repo);
    fs::write(repo.join("main.rs"), "fn main() {}\n").unwrap();
    git_commit_all(&repo, "initial");
    run_git(
        &repo,
        &["remote", "add", "origin", "git@github.com:alice/demo.git"],
    );

    let transcript_path = harness::transcript_fixture_path("valid_line1.jsonl");
    let payload_bytes = serde_json::to_vec(&json!({
        "cwd": repo.to_string_lossy(),
        "transcript_path": transcript_path.to_string_lossy(),
    }))
    .unwrap();

    let config = full_statusline_config(true);
    let mem_provider = StubMemory(Some((16_000_000_000, 4_000_000_000, 12_000_000_000)));
    let ext_pr = TestExtension { id: "pr_status" };
    let ext_unused = TestExtension { id: "unused_ext" };
    let t0 = 1_797_015_600_000_u64;

    // 1. Cold run populates C1, C2, C3, B1, D5, and demanded custom collector.
    let cold_opts = IngestOptions {
        cache_dir: Some(cache_dir.clone()),
        now_epoch_ms: Some(t0),
        extra_demand: DataDemand {
            custom_collectors: BTreeSet::from(["pr_status".to_owned()]),
            ..DataDemand::default()
        },
        collectors: vec![&ext_pr, &ext_unused],
        memory_provider: Some(&mem_provider),
        ..IngestOptions::default()
    };

    let cold = ingest_from_bytes(
        &payload_bytes,
        &config,
        RenderTarget::StatusLine,
        &cold_opts,
    );
    let cold_git = cold.git.as_ref().expect("cold git must be populated");
    let cold_repo_root = cold_git
        .core
        .as_ref()
        .map(|c| c.repo_root.as_str())
        .expect("cold git repo_root");
    assert_same_canonical_path(cold_repo_root, &repo);
    assert_eq!(
        cold_git.core.as_ref().and_then(|c| c.branch.as_deref()),
        Some("main")
    );
    assert_eq!(
        cold_git.worktree.as_ref().map(|w| w.worktree_count),
        Some(1)
    );
    assert_eq!(
        cold_git
            .remote
            .as_ref()
            .and_then(|r| r.origin.as_ref())
            .and_then(|o| o.web_url.as_deref()),
        Some("https://github.com/alice/demo")
    );
    assert!(matches!(
        cold.transcript_start,
        TranscriptStart::Available { .. }
    ));
    assert_eq!(
        cold.memory,
        Some(MemoryInfo {
            total_bytes: 16_000_000_000,
            used_bytes: 4_000_000_000,
            available_bytes: 12_000_000_000,
            used_percentage: 25.0,
        })
    );
    assert_eq!(
        cold.extension("pr_status"),
        Some(&json!({
            "cwd": repo.to_string_lossy(),
            "now": t0,
            "git_root": cold_repo_root,
        }))
    );
    assert!(cold.extension("unused_ext").is_none());

    // 2. Warm cache hit with nonexistent git_program must return exact GitInfo without spawning git.
    let warm_opts = IngestOptions {
        cache_dir: Some(cache_dir.clone()),
        now_epoch_ms: Some(t0 + 500),
        git_program: Some("/nonexistent-git-binary-warm-hit".to_owned()),
        memory_provider: Some(&mem_provider),
        ..IngestOptions::default()
    };
    let warm = ingest_from_bytes(
        &payload_bytes,
        &config,
        RenderTarget::StatusLine,
        &warm_opts,
    );
    assert_eq!(warm.git, cold.git);

    // 3. Title mode without Git/memory widgets must skip Git, memory, and B1 even with real repo.
    let title_opts = IngestOptions {
        cache_dir: Some(cache_dir.clone()),
        now_epoch_ms: Some(t0 + 10_000),
        git_program: Some("/nonexistent-git-binary-title-skip".to_owned()),
        memory_provider: Some(&mem_provider),
        ..IngestOptions::default()
    };
    let title_ctx = ingest_from_bytes(&payload_bytes, &config, RenderTarget::Title, &title_opts);
    assert!(title_ctx.git.is_none());
    assert!(title_ctx.memory.is_none());
    assert_eq!(title_ctx.transcript_start, TranscriptStart::Pending);

    // 4. Non-Git VCS hints ("jj" / "hg") skip Git even when .git exists on disk.
    for vcs_type in ["jj", "hg"] {
        let non_git_payload = serde_json::to_vec(&json!({
            "cwd": repo.to_string_lossy(),
            "vcs": { "type": vcs_type },
        }))
        .unwrap();
        let non_git_ctx = ingest_from_bytes(
            &non_git_payload,
            &config,
            RenderTarget::StatusLine,
            &IngestOptions {
                cache_dir: Some(cache_dir.clone()),
                now_epoch_ms: Some(t0 + 20_000),
                git_program: Some("/nonexistent-git-binary-vcs-gate".to_owned()),
                memory_provider: Some(&mem_provider),
                ..IngestOptions::default()
            },
        );
        assert!(
            non_git_ctx.git.is_none(),
            "vcs.type={vcs_type} must suppress Git collectors"
        );
    }
}

#[cfg(unix)]
#[test]
fn negative_cache_suppresses_repeated_timed_out_git_spawns_until_ttl_expires() {
    use std::os::unix::fs::PermissionsExt;

    use agy_statusline::ingest::{CacheLookup, CachePolicy, DiskCache, GitCoreInfo};

    let root = TempDirGuard::new("neg-cache-timeout");
    let repo = root.path().join("repo");
    let cache_dir = root.path().join("cache");
    let marker = root.path().join("spawned.marker");

    git_init_main(&repo);
    fs::write(repo.join("a.txt"), "hello\n").unwrap();
    git_commit_all(&repo, "init");

    let slow_git = root.path().join("slow-git");
    fs::write(&slow_git, "#!/bin/sh\nexec sleep 5\n").unwrap();
    let mut perms = fs::metadata(&slow_git).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&slow_git, perms).unwrap();

    let marker_git = root.path().join("marker-git");
    fs::write(
        &marker_git,
        format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display()),
    )
    .unwrap();
    let mut marker_perms = fs::metadata(&marker_git).unwrap().permissions();
    marker_perms.set_mode(0o755);
    fs::set_permissions(&marker_git, marker_perms).unwrap();

    let config = Config {
        lines: vec![LineConfig {
            widgets: vec![WidgetInstance::new(widget_ids::GIT_STATUS)],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    let payload = serde_json::to_vec(&json!({ "cwd": repo.to_string_lossy() })).unwrap();
    let t0 = 1_797_015_700_000_u64;

    // First run hits slow_git and times out -> writes negative cache entry.
    let timed_out_ctx = ingest_from_bytes(
        &payload,
        &config,
        RenderTarget::StatusLine,
        &IngestOptions {
            cache_dir: Some(cache_dir.clone()),
            git_timeout: Duration::from_millis(40),
            now_epoch_ms: Some(t0),
            git_program: Some(slow_git.to_string_lossy().into_owned()),
            ..IngestOptions::default()
        },
    );
    assert!(timed_out_ctx.git.is_none());

    let canonical_repo = fs::canonicalize(&repo)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let cache = DiskCache::new(&cache_dir);
    assert_eq!(
        cache.get::<GitCoreInfo>("git_core_diff", &canonical_repo, t0 + 1_000),
        CacheLookup::NegativeHit
    );

    // Second run within negative_ttl_ms (5000ms) must NOT invoke marker_git at all.
    let suppressed_ctx = ingest_from_bytes(
        &payload,
        &config,
        RenderTarget::StatusLine,
        &IngestOptions {
            cache_dir: Some(cache_dir.clone()),
            now_epoch_ms: Some(t0 + 1_000),
            git_program: Some(marker_git.to_string_lossy().into_owned()),
            ..IngestOptions::default()
        },
    );
    assert!(suppressed_ctx.git.is_none());
    assert!(
        !marker.exists(),
        "negative cache hit must suppress subprocess execution"
    );

    // After negative_ttl_ms expires, real git recovers and populates C1.
    let recovered_ctx = ingest_from_bytes(
        &payload,
        &config,
        RenderTarget::StatusLine,
        &IngestOptions {
            cache_dir: Some(cache_dir),
            now_epoch_ms: Some(t0 + CachePolicy::default().negative_ttl_ms + 1),
            ..IngestOptions::default()
        },
    );
    assert_eq!(
        recovered_ctx
            .git
            .as_ref()
            .and_then(|g| g.core.as_ref())
            .and_then(|c| c.branch.as_deref()),
        Some("main")
    );
}

#[test]
fn subagents_tracker_multi_batch_folding_lingering_done_and_session_fallback() {
    let root = TempDirGuard::new("subagents-multi-batch");
    let cache_dir = root.path().join("cache");
    let config = Config {
        lines: vec![LineConfig {
            widgets: vec![WidgetInstance::new(widget_ids::SUBAGENTS)],
            ..LineConfig::default()
        }],
        ..Config::default()
    };

    let t0 = 1_797_015_800_000_u64;
    let invoke = |conv_id: Option<&str>, sess_id: Option<&str>, subs: Value, ts: u64| {
        let payload = serde_json::to_vec(&json!({
            "conversation_id": conv_id,
            "session_id": sess_id,
            "subagents": subs,
        }))
        .unwrap();
        ingest_from_bytes(
            &payload,
            &config,
            RenderTarget::StatusLine,
            &IngestOptions {
                cache_dir: Some(cache_dir.clone()),
                now_epoch_ms: Some(ts),
                ..IngestOptions::default()
            },
        )
    };

    // 1. 2 active (sub-1, sub-2) -> (2, 2, 0)
    let c1 = invoke(
        Some("conv-1"),
        Some("sess-1"),
        json!([
            { "id": "sub-1", "state": "WORKING" },
            { "id": "sub-2", "state": "RUNNING" }
        ]),
        t0,
    );
    assert_eq!(
        c1.subagents_tracker,
        Some(SubagentsTrackerSnapshot {
            active: 2,
            total: 2,
            stale: 0
        })
    );

    // 2. 1 active (sub-1) -> (1, 2, 0)
    let c2 = invoke(
        Some("conv-1"),
        Some("sess-1"),
        json!([{ "id": "sub-1", "state": "WORKING" }]),
        t0 + 1_000,
    );
    assert_eq!(
        c2.subagents_tracker,
        Some(SubagentsTrackerSnapshot {
            active: 1,
            total: 2,
            stale: 0
        })
    );

    // 3. Mid-batch spawn (sub-1, sub-3) -> (2, 3, 0)
    let c3 = invoke(
        Some("conv-1"),
        Some("sess-1"),
        json!([
            { "id": "sub-1", "state": "WORKING" },
            { "id": "sub-3", "state": "TOOL_USE" }
        ]),
        t0 + 2_000,
    );
    assert_eq!(
        c3.subagents_tracker,
        Some(SubagentsTrackerSnapshot {
            active: 2,
            total: 3,
            stale: 0
        })
    );

    // 4. 0 active -> folds batch total (3) into stale: (0, 0, 3)
    let c4 = invoke(Some("conv-1"), Some("sess-1"), json!([]), t0 + 3_000);
    assert_eq!(
        c4.subagents_tracker,
        Some(SubagentsTrackerSnapshot {
            active: 0,
            total: 0,
            stale: 3
        })
    );

    // 5. Repeated 0-active with lingering DONE/IDLE entries stays idempotent at (0, 0, 3)
    let c5 = invoke(
        Some("conv-1"),
        Some("sess-1"),
        json!([
            { "id": "sub-1", "state": "DONE" },
            { "id": "sub-2", "state": "IDLE" },
            { "id": "sub-3", "state": "COMPLETED" }
        ]),
        t0 + 4_000,
    );
    assert_eq!(
        c5.subagents_tracker,
        Some(SubagentsTrackerSnapshot {
            active: 0,
            total: 0,
            stale: 3
        })
    );

    // 6. New batch (sub-4) with lingering DONE sub-1 -> (1, 1, 3)
    let c6 = invoke(
        Some("conv-1"),
        Some("sess-1"),
        json!([
            { "id": "sub-1", "state": "DONE" },
            { "id": "sub-4", "state": "WORKING" }
        ]),
        t0 + 5_000,
    );
    assert_eq!(
        c6.subagents_tracker,
        Some(SubagentsTrackerSnapshot {
            active: 1,
            total: 1,
            stale: 3
        })
    );

    // Blank conversation_id falls back cleanly to session_id scope.
    let s1 = invoke(
        Some("   "),
        Some("sess-only"),
        json!([{ "id": "s-a", "state": "WORKING" }]),
        t0 + 6_000,
    );
    assert_eq!(
        s1.subagents_tracker,
        Some(SubagentsTrackerSnapshot {
            active: 1,
            total: 1,
            stale: 0
        })
    );
    let s2 = invoke(None, Some("sess-only"), json!([]), t0 + 7_000);
    assert_eq!(
        s2.subagents_tracker,
        Some(SubagentsTrackerSnapshot {
            active: 0,
            total: 0,
            stale: 1
        })
    );
}

#[test]
fn subagents_tracker_respects_read_only_cache_no_session_fallback_and_corrupt_expired_recovery() {
    let root = TempDirGuard::new("subagents-safety");
    let ro_cache_dir = root.path().join("ro-cache");
    let rw_cache_dir = root.path().join("rw-cache");
    let config = Config {
        lines: vec![LineConfig {
            widgets: vec![WidgetInstance::new(widget_ids::SUBAGENTS)],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    let t0 = 1_797_015_900_000_u64;

    // 1. read_only_cache=true must not create cache dir or files on disk.
    let ro_payload = serde_json::to_vec(&json!({
        "conversation_id": "conv-ro",
        "subagents": [
            { "id": "s1", "state": "WORKING" },
            { "id": "s2", "state": "DONE" }
        ]
    }))
    .unwrap();
    let ro_ctx = ingest_from_bytes(
        &ro_payload,
        &config,
        RenderTarget::StatusLine,
        &IngestOptions {
            cache_dir: Some(ro_cache_dir.clone()),
            now_epoch_ms: Some(t0),
            read_only_cache: true,
            ..IngestOptions::default()
        },
    );
    assert_eq!(
        ro_ctx.subagents_tracker,
        Some(SubagentsTrackerSnapshot {
            active: 1,
            total: 2,
            stale: 0
        })
    );
    assert!(!ro_cache_dir.exists());

    // 2. Absent both conversation_id and session_id falls back deterministically with zero writes.
    let stateless_payload = serde_json::to_vec(&json!({
        "subagents": [
            { "id": "s1", "state": "WORKING" },
            { "id": "s2", "state": "DONE" }
        ]
    }))
    .unwrap();
    let stateless_ctx = ingest_from_bytes(
        &stateless_payload,
        &config,
        RenderTarget::StatusLine,
        &IngestOptions {
            cache_dir: Some(ro_cache_dir.clone()),
            now_epoch_ms: Some(t0),
            ..IngestOptions::default()
        },
    );
    assert_eq!(
        stateless_ctx.subagents_tracker,
        Some(SubagentsTrackerSnapshot {
            active: 1,
            total: 2,
            stale: 0
        })
    );
    assert!(!ro_cache_dir.exists());

    // 3. Corrupt, future-skewed, and expired cache entries recover cleanly and write valid JSON.
    let cache = DiskCache::new(&rw_cache_dir);
    let entry_path = cache.entry_path(COLLECTOR_ID_SUBAGENTS_TRACKER, "conv-recover");
    fs::create_dir_all(&rw_cache_dir).unwrap();
    fs::write(&entry_path, b"{corrupt").unwrap();

    let recover_payload = serde_json::to_vec(&json!({
        "conversation_id": "conv-recover",
        "subagents": [{ "id": "r1", "state": "WORKING" }]
    }))
    .unwrap();
    let recovered = ingest_from_bytes(
        &recover_payload,
        &config,
        RenderTarget::StatusLine,
        &IngestOptions {
            cache_dir: Some(rw_cache_dir.clone()),
            now_epoch_ms: Some(t0),
            ..IngestOptions::default()
        },
    );
    assert_eq!(
        recovered.subagents_tracker,
        Some(SubagentsTrackerSnapshot {
            active: 1,
            total: 1,
            stale: 0
        })
    );

    // read_only_cache=true reads existing cached state without mutating disk.
    let before_bytes = fs::read(&entry_path).unwrap();
    let ro_existing = ingest_from_bytes(
        &serde_json::to_vec(&json!({
            "conversation_id": "conv-recover",
            "subagents": []
        }))
        .unwrap(),
        &config,
        RenderTarget::StatusLine,
        &IngestOptions {
            cache_dir: Some(rw_cache_dir.clone()),
            now_epoch_ms: Some(t0 + 1_000),
            read_only_cache: true,
            ..IngestOptions::default()
        },
    );
    assert_eq!(
        ro_existing.subagents_tracker,
        Some(SubagentsTrackerSnapshot {
            active: 0,
            total: 0,
            stale: 1
        })
    );
    assert_eq!(fs::read(&entry_path).unwrap(), before_bytes);

    // Future-written entry (clock skew) is treated as miss and overwritten cleanly.
    let future_state = SubagentsTrackerState {
        batch_total: 99,
        stale: 99,
        ..SubagentsTrackerState::default()
    };
    cache
        .put_ok(
            COLLECTOR_ID_SUBAGENTS_TRACKER,
            "conv-recover",
            &future_state,
            t0 + 50_000,
            CachePolicy::default().subagents_tracker_ttl_ms,
        )
        .unwrap();
    let skew_ctx = ingest_from_bytes(
        &recover_payload,
        &config,
        RenderTarget::StatusLine,
        &IngestOptions {
            cache_dir: Some(rw_cache_dir.clone()),
            now_epoch_ms: Some(t0 + 10_000),
            ..IngestOptions::default()
        },
    );
    assert_eq!(
        skew_ctx.subagents_tracker,
        Some(SubagentsTrackerSnapshot {
            active: 1,
            total: 1,
            stale: 0
        })
    );

    // Expired (> 24h) entry is treated as miss and resets cleanly.
    let expired_ctx = ingest_from_bytes(
        &recover_payload,
        &config,
        RenderTarget::StatusLine,
        &IngestOptions {
            cache_dir: Some(rw_cache_dir),
            now_epoch_ms: Some(t0 + 10_000 + CachePolicy::default().subagents_tracker_ttl_ms),
            ..IngestOptions::default()
        },
    );
    assert_eq!(
        expired_ctx.subagents_tracker,
        Some(SubagentsTrackerSnapshot {
            active: 1,
            total: 1,
            stale: 0
        })
    );
}
