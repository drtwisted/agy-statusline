mod harness;

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use agy_statusline::ingest::{
    COLLECTOR_ID_SUBAGENTS_TRACKER, CacheLookup, CachePolicy, DiskCache, GitCoreInfo,
    MAX_LINE1_BYTES, MemoryProvider, SubagentsTrackerState, TranscriptStart, cache_key_filename,
    collect_memory, collect_memory_with, parse_rfc3339_to_epoch_ms, peek_transcript_start,
    resolve_cache_dir_with_env,
};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

fn env_from<'a>(
    pairs: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> impl Fn(&str) -> Option<OsString> {
    let map: HashMap<String, OsString> = pairs
        .into_iter()
        .map(|(k, v)| (k.to_owned(), OsString::from(v)))
        .collect();
    move |key| map.get(key).cloned()
}

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock must be after UNIX_EPOCH")
        .as_nanos();
    let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "agy-statusline-phase2-{label}-{}-{nanos}-{seq}",
        std::process::id()
    ))
}

struct MockMemoryProvider {
    reading: Option<(u64, u64, u64)>,
}

impl MemoryProvider for MockMemoryProvider {
    fn read_memory(&self) -> Option<(u64, u64, u64)> {
        self.reading
    }
}

#[test]
fn cache_dir_precedence_covers_env_override_xdg_and_platform_defaults() {
    let all_set = env_from([
        ("AGY_STATUSLINE_CACHE_DIR", "/override/agy-cache"),
        ("XDG_CACHE_HOME", "/xdg/cache"),
        ("HOME", "/home/alice"),
        ("LOCALAPPDATA", "C:\\Users\\alice\\AppData\\Local"),
    ]);
    assert_eq!(
        resolve_cache_dir_with_env(&all_set, false),
        PathBuf::from("/override/agy-cache")
    );
    assert_eq!(
        resolve_cache_dir_with_env(&all_set, true),
        PathBuf::from("/override/agy-cache")
    );

    let blank_override_falls_back_to_xdg = env_from([
        ("AGY_STATUSLINE_CACHE_DIR", "  \t "),
        ("XDG_CACHE_HOME", "/xdg/cache"),
        ("HOME", "/home/alice"),
    ]);
    assert_eq!(
        resolve_cache_dir_with_env(&blank_override_falls_back_to_xdg, false),
        PathBuf::from("/xdg/cache").join("agy-statusline")
    );

    let unix_home_default = env_from([("XDG_CACHE_HOME", ""), ("HOME", "/home/alice")]);
    assert_eq!(
        resolve_cache_dir_with_env(&unix_home_default, false),
        PathBuf::from("/home/alice/.cache/agy-statusline")
    );

    let windows_localappdata_default =
        env_from([("LOCALAPPDATA", "C:\\Users\\alice\\AppData\\Local")]);
    assert_eq!(
        resolve_cache_dir_with_env(&windows_localappdata_default, true),
        PathBuf::from("C:\\Users\\alice\\AppData\\Local")
            .join("agy-statusline")
            .join("cache")
    );

    let unset_env = env_from([]);
    let expected_temp = std::env::temp_dir().join("agy-statusline-cache");
    assert_eq!(resolve_cache_dir_with_env(&unset_env, false), expected_temp);
    assert_eq!(resolve_cache_dir_with_env(&unset_env, true), expected_temp);
}

#[test]
fn disk_cache_positive_and_negative_ttl_boundaries_and_recovery() {
    let dir = unique_temp_dir("cache-ttl-recovery");
    let cache = DiskCache::new(&dir);
    let policy = CachePolicy::default();
    assert_eq!(policy.git_core_ttl_ms, 2_000);
    assert_eq!(policy.git_worktree_ttl_ms, 15_000);
    assert_eq!(policy.git_remote_ttl_ms, 15_000);
    assert_eq!(policy.subagents_tracker_ttl_ms, 86_400_000);
    assert_eq!(policy.negative_ttl_ms, 5_000);

    let scope = "/Users/shyguy/playground/agy-statusline";
    let t = 1_797_015_600_000_u64;
    let info = GitCoreInfo {
        repo_root: scope.to_owned(),
        branch: Some("main".to_owned()),
        short_sha: Some("abc1234".to_owned()),
        is_dirty: true,
        staged_count: 1,
        ..GitCoreInfo::default()
    };

    cache
        .put_ok("git_core", scope, &info, t, policy.git_core_ttl_ms)
        .expect("writing positive cache entry should succeed");

    assert_eq!(
        cache.get::<GitCoreInfo>("git_core", scope, t + 1_999),
        CacheLookup::Hit(info.clone())
    );
    assert_eq!(
        cache.get::<GitCoreInfo>("git_core", scope, t + 2_000),
        CacheLookup::Miss
    );
    // Backward clock jump must invalidate rather than pin stale cache.
    assert_eq!(
        cache.get::<GitCoreInfo>("git_core", scope, t - 10),
        CacheLookup::Miss
    );

    // Negative caching suppresses immediate retries within negative_ttl_ms.
    cache
        .put_negative("git_remote", scope, t, policy.negative_ttl_ms)
        .expect("writing negative cache entry should succeed");
    assert_eq!(
        cache.get::<String>("git_remote", scope, t + 4_999),
        CacheLookup::NegativeHit
    );
    assert_eq!(
        cache.get::<String>("git_remote", scope, t + 5_000),
        CacheLookup::Miss
    );

    // Corrupt JSON and incompatible envelope schemaVersion recover cleanly.
    let target = cache.entry_path("git_core", scope);
    assert_eq!(
        target.file_name().and_then(|n| n.to_str()),
        Some(cache_key_filename("git_core", scope).as_str())
    );

    fs::write(&target, b"{corrupt-truncated-json").expect("corrupt cache file");
    assert_eq!(
        cache.get::<GitCoreInfo>("git_core", scope, t),
        CacheLookup::Miss
    );

    fs::write(
        &target,
        br#"{"schemaVersion":2,"writtenAtMs":1797015600000,"ttlMs":5000,"kind":"ok","value":{}}"#,
    )
    .expect("incompatible schemaVersion file");
    assert_eq!(
        cache.get::<GitCoreInfo>("git_core", scope, t),
        CacheLookup::Miss
    );

    cache
        .put_ok("git_core", scope, &info, t + 10_000, policy.git_core_ttl_ms)
        .expect("atomic overwrite should recover corrupt cache file");
    assert_eq!(
        cache.get::<GitCoreInfo>("git_core", scope, t + 10_500),
        CacheLookup::Hit(info)
    );

    let leftovers: Vec<_> = fs::read_dir(&dir)
        .expect("read cache directory")
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().and_then(|e| e.to_str()) == Some("tmp"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "no temporary files should remain after atomic rename"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn wave1_transcript_fixtures_and_64kib_cap_behave_per_spec() {
    let valid_path = harness::transcript_fixture_path("valid_line1.jsonl");
    assert_eq!(
        peek_transcript_start(Some(&valid_path)),
        TranscriptStart::Available {
            created_at_epoch_ms: 1_797_015_600_000,
            raw: "2026-12-11T19:00:00Z".to_owned(),
        }
    );

    let empty_path = harness::transcript_fixture_path("empty.jsonl");
    assert_eq!(
        peek_transcript_start(Some(&empty_path)),
        TranscriptStart::Pending
    );

    let malformed_path = harness::transcript_fixture_path("malformed_line1.jsonl");
    assert!(
        matches!(
            peek_transcript_start(Some(&malformed_path)),
            TranscriptStart::Invalid { .. }
        ),
        "malformed line 1 must return Invalid without reading valid line 2"
    );

    assert_eq!(peek_transcript_start(None), TranscriptStart::Pending);
    let temp_dir = unique_temp_dir("transcript");
    fs::create_dir_all(&temp_dir).expect("create transcript temp dir");
    let nonexistent = temp_dir.join("does-not-exist.jsonl");
    assert_eq!(
        peek_transcript_start(Some(&nonexistent)),
        TranscriptStart::Pending
    );

    // Oversized line 1 (> 64 KiB) must be rejected without scanning line 2.
    let oversized_path = temp_dir.join("oversized.jsonl");
    let prefix = "{\"created_at\":\"2026-12-11T19:00:00Z\",\"pad\":\"";
    let pad_len = MAX_LINE1_BYTES - prefix.len() + 16;
    let mut oversized = String::with_capacity(MAX_LINE1_BYTES + 128);
    oversized.push_str(prefix);
    oversized.extend(std::iter::repeat_n('x', pad_len));
    oversized.push_str("\"}\n{\"created_at\":\"2026-12-11T19:00:00Z\"}\n");
    fs::write(&oversized_path, oversized.as_bytes()).expect("write oversized transcript");
    assert!(matches!(
        peek_transcript_start(Some(&oversized_path)),
        TranscriptStart::Invalid { .. }
    ));

    // Boundary check: line 1 at exact MAX_LINE1_BYTES (including trailing `\n`) succeeds.
    let exact_path = temp_dir.join("exact_64kib.jsonl");
    let suffix = "\"}\n";
    let exact_pad_len = MAX_LINE1_BYTES - prefix.len() - suffix.len();
    let mut exact = String::with_capacity(MAX_LINE1_BYTES);
    exact.push_str(prefix);
    exact.extend(std::iter::repeat_n('y', exact_pad_len));
    exact.push_str(suffix);
    assert_eq!(exact.len(), MAX_LINE1_BYTES);
    fs::write(&exact_path, exact.as_bytes()).expect("write exact 64 KiB transcript");
    assert_eq!(
        peek_transcript_start(Some(&exact_path)),
        TranscriptStart::Available {
            created_at_epoch_ms: 1_797_015_600_000,
            raw: "2026-12-11T19:00:00Z".to_owned(),
        }
    );

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn rfc3339_parser_handles_offsets_fractional_seconds_and_leap_years() {
    assert_eq!(
        parse_rfc3339_to_epoch_ms("2026-12-11T21:00:00.250+02:00"),
        Some(1_797_015_600_250)
    );
    assert_eq!(
        parse_rfc3339_to_epoch_ms("2026-12-11T14:00:00-05:00"),
        Some(1_797_015_600_000)
    );
    assert_eq!(
        parse_rfc3339_to_epoch_ms("2026-12-11T19:00:00.5Z"),
        Some(1_797_015_600_500)
    );

    // Leap year rules: 2024 and 2000 are leap years; 2025 and 1900 are not.
    assert!(parse_rfc3339_to_epoch_ms("2024-02-29T12:00:00Z").is_some());
    assert!(parse_rfc3339_to_epoch_ms("2000-02-29T12:00:00Z").is_some());
    assert_eq!(parse_rfc3339_to_epoch_ms("2025-02-29T12:00:00Z"), None);
    assert_eq!(parse_rfc3339_to_epoch_ms("1900-02-29T12:00:00Z"), None);

    // Invalid calendar dates, offsets, and pre-1970 instants are rejected.
    assert_eq!(parse_rfc3339_to_epoch_ms("2026-04-31T00:00:00Z"), None);
    assert_eq!(parse_rfc3339_to_epoch_ms("2026-12-11T19:00:00+00:60"), None);
    assert_eq!(parse_rfc3339_to_epoch_ms("1970-01-01T00:00:00+02:00"), None);
}

#[test]
fn memory_collector_supports_live_host_and_injected_providers() {
    let live = collect_memory().expect("live host RAM collection should succeed");
    assert!(live.total_bytes > 0);
    assert!(live.used_bytes <= live.total_bytes);
    assert!((0.0..=100.0).contains(&live.used_percentage));

    assert_eq!(
        collect_memory_with(&MockMemoryProvider {
            reading: Some((0, 0, 0)),
        }),
        None
    );
    assert_eq!(
        collect_memory_with(&MockMemoryProvider { reading: None }),
        None
    );

    let injected = collect_memory_with(&MockMemoryProvider {
        reading: Some((8_000_000_000, 2_000_000_000, 6_000_000_000)),
    })
    .expect("injected memory reading should succeed");
    assert_eq!(injected.total_bytes, 8_000_000_000);
    assert_eq!(injected.used_bytes, 2_000_000_000);
    assert_eq!(injected.available_bytes, 6_000_000_000);
    assert!((injected.used_percentage - 25.0).abs() < 1e-9);
}

#[test]
fn subagents_tracker_cache_respects_24h_ttl_clock_skew_and_corrupt_recovery() {
    let dir = unique_temp_dir("subagents-ttl");
    let cache = DiskCache::new(&dir);
    let policy = CachePolicy::default();
    let scope = "conv-ttl-check";
    let t0 = 1_797_015_600_000_u64;

    let mut state = SubagentsTrackerState {
        batch_total: 2,
        stale: 3,
        ..SubagentsTrackerState::default()
    };
    state.batch_ids.insert("sub-1".to_owned());
    state.archived_ids.insert("sub-0".to_owned());

    cache
        .put_ok(
            COLLECTOR_ID_SUBAGENTS_TRACKER,
            scope,
            &state,
            t0,
            policy.subagents_tracker_ttl_ms,
        )
        .expect("writing subagents tracker cache entry should succeed");

    assert_eq!(
        cache.get::<SubagentsTrackerState>(
            COLLECTOR_ID_SUBAGENTS_TRACKER,
            scope,
            t0 + policy.subagents_tracker_ttl_ms - 1
        ),
        CacheLookup::Hit(state.clone())
    );
    assert_eq!(
        cache.get::<SubagentsTrackerState>(
            COLLECTOR_ID_SUBAGENTS_TRACKER,
            scope,
            t0 + policy.subagents_tracker_ttl_ms
        ),
        CacheLookup::Miss
    );
    assert_eq!(
        cache.get::<SubagentsTrackerState>(COLLECTOR_ID_SUBAGENTS_TRACKER, scope, t0 - 1),
        CacheLookup::Miss
    );

    let entry_path = cache.entry_path(COLLECTOR_ID_SUBAGENTS_TRACKER, scope);
    fs::write(&entry_path, b"{broken-json").expect("corrupt tracker file");
    assert_eq!(
        cache.get::<SubagentsTrackerState>(COLLECTOR_ID_SUBAGENTS_TRACKER, scope, t0),
        CacheLookup::Miss
    );

    let _ = fs::remove_dir_all(&dir);
}
