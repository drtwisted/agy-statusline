//! Cross-platform atomic disk TTL cache with negative caching and corruption recovery.

use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

const CACHE_DIR_ENV_VAR: &str = "AGY_STATUSLINE_CACHE_DIR";
const XDG_CACHE_HOME_ENV_VAR: &str = "XDG_CACHE_HOME";
const HOME_ENV_VAR: &str = "HOME";
const LOCALAPPDATA_ENV_VAR: &str = "LOCALAPPDATA";
const APP_DIR_NAME: &str = "agy-statusline";
const WINDOWS_CACHE_SUBDIR: &str = "cache";
const FALLBACK_TEMP_DIR_NAME: &str = "agy-statusline-cache";

const CACHE_SCHEMA_VERSION: u32 = 1;
const FNV1A_OFFSET_BASIS_128: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
const FNV1A_PRIME_128: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
const MAX_TEMP_CREATE_ATTEMPTS: usize = 16;

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Default TTL policy (in milliseconds) for cached ingestion collectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CachePolicy {
    /// Positive TTL for core Git status (`C1`), in milliseconds.
    pub git_core_ttl_ms: u64,
    /// Positive TTL for Git worktree metadata (`C2`), in milliseconds.
    pub git_worktree_ttl_ms: u64,
    /// Positive TTL for Git remote/fork topology (`C3`), in milliseconds.
    pub git_remote_ttl_ms: u64,
    /// Positive TTL for per-session rolling subagents tracker state, in milliseconds.
    pub subagents_tracker_ttl_ms: u64,
    /// Negative TTL applied after transient collector failures or timeouts, in milliseconds.
    pub negative_ttl_ms: u64,
}

impl Default for CachePolicy {
    fn default() -> Self {
        Self {
            git_core_ttl_ms: 2_000,
            git_worktree_ttl_ms: 15_000,
            git_remote_ttl_ms: 15_000,
            subagents_tracker_ttl_ms: 86_400_000,
            negative_ttl_ms: 5_000,
        }
    }
}

/// Outcome of reading a cache entry at an evaluation timestamp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CacheLookup<T> {
    /// Fresh positive cache entry was found and decoded.
    Hit(T),
    /// Fresh negative cache marker was found, suppressing immediate retry.
    NegativeHit,
    /// Entry was absent, expired, skewed in the future, or unreadable/corrupt.
    Miss,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum EntryKind {
    Ok,
    Negative,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CacheEnvelope<T> {
    schema_version: u32,
    written_at_ms: u64,
    ttl_ms: u64,
    kind: EntryKind,
    value: Option<T>,
}

/// Resolves the cache root directory using process environment variables and host OS.
///
/// Precedence order:
/// 1. `AGY_STATUSLINE_CACHE_DIR`
/// 2. `$XDG_CACHE_HOME/agy-statusline`
/// 3. Platform fallback (`$HOME/.cache/agy-statusline` on Unix/macOS;
///    `%LOCALAPPDATA%\agy-statusline\cache` on Windows), falling back to
///    `std::env::temp_dir().join("agy-statusline-cache")` if the home/local appdata
///    variable is unset or blank.
#[must_use]
pub fn resolve_cache_dir() -> PathBuf {
    resolve_cache_dir_with_env(|key| std::env::var_os(key), cfg!(windows))
}

/// Resolves the cache root directory using an injectable environment lookup and platform flag.
///
/// Empty or whitespace-only environment variable values are treated as unset.
#[must_use]
pub fn resolve_cache_dir_with_env(
    env_get: impl Fn(&str) -> Option<OsString>,
    is_windows: bool,
) -> PathBuf {
    if let Some(override_dir) = non_blank_env(&env_get, CACHE_DIR_ENV_VAR) {
        return PathBuf::from(override_dir);
    }

    if let Some(xdg_cache) = non_blank_env(&env_get, XDG_CACHE_HOME_ENV_VAR) {
        return PathBuf::from(xdg_cache).join(APP_DIR_NAME);
    }

    if is_windows {
        if let Some(local_appdata) = non_blank_env(&env_get, LOCALAPPDATA_ENV_VAR) {
            return PathBuf::from(local_appdata)
                .join(APP_DIR_NAME)
                .join(WINDOWS_CACHE_SUBDIR);
        }
    } else if let Some(home) = non_blank_env(&env_get, HOME_ENV_VAR) {
        return PathBuf::from(home).join(".cache").join(APP_DIR_NAME);
    }

    std::env::temp_dir().join(FALLBACK_TEMP_DIR_NAME)
}

/// Computes a deterministic, filesystem-safe cache entry filename for `(collector_id, scope_key)`.
///
/// The key is derived from a 128-bit FNV-1a digest of `"{collector_id}\0{scope_key}"`, formatted
/// as `<sanitized_collector_id>-<32-hex-chars>.json`.
#[must_use]
pub fn cache_key_filename(collector_id: &str, scope_key: &str) -> String {
    let prefix = sanitize_collector_id(collector_id);
    let mut hash = FNV1A_OFFSET_BASIS_128;
    hash = fnv1a_update(hash, collector_id.as_bytes());
    hash = fnv1a_update(hash, &[0]);
    hash = fnv1a_update(hash, scope_key.as_bytes());
    format!("{prefix}-{hash:032x}.json")
}

/// Ephemeral atomic disk TTL cache storing JSON envelopes under a root directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskCache {
    root: PathBuf,
}

impl DiskCache {
    /// Creates a [`DiskCache`] rooted at `root`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Creates a [`DiskCache`] rooted at [`resolve_cache_dir()`].
    #[must_use]
    pub fn from_env() -> Self {
        Self::new(resolve_cache_dir())
    }

    /// Returns the root directory used by this cache instance.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Returns the full path of the cache file for `(collector_id, scope_key)`.
    #[must_use]
    pub fn entry_path(&self, collector_id: &str, scope_key: &str) -> PathBuf {
        self.root.join(cache_key_filename(collector_id, scope_key))
    }

    /// Looks up a cached entry for `(collector_id, scope_key)` at `now_epoch_ms`.
    ///
    /// Missing files, corrupt JSON, incompatible schema versions, backward clock jumps
    /// (`now_epoch_ms < written_at_ms`), and expired entries (`now_epoch_ms - written_at_ms >= ttl_ms`)
    /// all return [`CacheLookup::Miss`] without panicking.
    #[must_use]
    pub fn get<T: DeserializeOwned>(
        &self,
        collector_id: &str,
        scope_key: &str,
        now_epoch_ms: u64,
    ) -> CacheLookup<T> {
        let path = self.entry_path(collector_id, scope_key);
        let Ok(bytes) = fs::read(path) else {
            return CacheLookup::Miss;
        };

        let Ok(envelope) = serde_json::from_slice::<CacheEnvelope<T>>(&bytes) else {
            return CacheLookup::Miss;
        };

        if envelope.schema_version != CACHE_SCHEMA_VERSION {
            return CacheLookup::Miss;
        }

        let Some(age_ms) = now_epoch_ms.checked_sub(envelope.written_at_ms) else {
            // Backward clock jump: treat as miss so stale data cannot remain pinned.
            return CacheLookup::Miss;
        };

        if age_ms >= envelope.ttl_ms {
            return CacheLookup::Miss;
        }

        match envelope.kind {
            EntryKind::Ok => match envelope.value {
                Some(value) => CacheLookup::Hit(value),
                None => CacheLookup::Miss,
            },
            EntryKind::Negative => CacheLookup::NegativeHit,
        }
    }

    /// Atomically writes a positive cache entry for `(collector_id, scope_key)`.
    ///
    /// # Errors
    ///
    /// Returns an `io::Error` if serialization, directory creation, temporary file creation,
    /// writing, or atomic rename fails.
    pub fn put_ok<T: Serialize>(
        &self,
        collector_id: &str,
        scope_key: &str,
        value: &T,
        written_at_ms: u64,
        ttl_ms: u64,
    ) -> io::Result<()> {
        let envelope = CacheEnvelope {
            schema_version: CACHE_SCHEMA_VERSION,
            written_at_ms,
            ttl_ms,
            kind: EntryKind::Ok,
            value: Some(value),
        };
        self.write_envelope(collector_id, scope_key, &envelope)
    }

    /// Atomically writes a negative cache marker for `(collector_id, scope_key)`.
    ///
    /// # Errors
    ///
    /// Returns an `io::Error` if serialization, directory creation, temporary file creation,
    /// writing, or atomic rename fails.
    pub fn put_negative(
        &self,
        collector_id: &str,
        scope_key: &str,
        written_at_ms: u64,
        ttl_ms: u64,
    ) -> io::Result<()> {
        let envelope: CacheEnvelope<()> = CacheEnvelope {
            schema_version: CACHE_SCHEMA_VERSION,
            written_at_ms,
            ttl_ms,
            kind: EntryKind::Negative,
            value: None,
        };
        self.write_envelope(collector_id, scope_key, &envelope)
    }

    fn write_envelope<T: Serialize>(
        &self,
        collector_id: &str,
        scope_key: &str,
        envelope: &CacheEnvelope<T>,
    ) -> io::Result<()> {
        let payload = serde_json::to_vec(envelope)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;

        fs::create_dir_all(&self.root)?;

        let filename = cache_key_filename(collector_id, scope_key);
        let target_path = self.root.join(&filename);
        let pid = std::process::id();

        for _ in 0..MAX_TEMP_CREATE_ATTEMPTS {
            let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
            let temp_path = self.root.join(format!(".{filename}.{pid}.{seq}.tmp"));

            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp_path)
            {
                Ok(mut file) => {
                    let write_result = file.write_all(&payload);
                    drop(file);

                    if let Err(err) = write_result {
                        let _ = fs::remove_file(&temp_path);
                        return Err(err);
                    }

                    // Ephemeral rebuildable cache entries deliberately omit `sync_all()` to avoid
                    // multi-millisecond `F_FULLFSYNC` stalls during 300ms statusline repaints.
                    if let Err(err) = fs::rename(&temp_path, &target_path) {
                        let _ = fs::remove_file(&temp_path);
                        return Err(err);
                    }

                    return Ok(());
                }
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
                Err(err) => return Err(err),
            }
        }

        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "exhausted attempts to allocate unique cache temporary file",
        ))
    }
}

fn fnv1a_update(mut hash: u128, bytes: &[u8]) -> u128 {
    for &byte in bytes {
        hash ^= u128::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME_128);
    }
    hash
}

fn sanitize_collector_id(collector_id: &str) -> String {
    let sanitized: String = collector_id
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if sanitized.is_empty() {
        "cache".to_owned()
    } else {
        sanitized
    }
}

fn non_blank_env(env_get: &impl Fn(&str) -> Option<OsString>, key: &str) -> Option<OsString> {
    env_get(key).filter(|value| !is_blank_os_str(value.as_os_str()))
}

fn is_blank_os_str(value: &OsStr) -> bool {
    match value.to_str() {
        Some(s) => s.trim().is_empty(),
        None => value.is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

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
        let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "agy-statusline-cache-{label}-{}-{nanos}-{seq}",
            std::process::id()
        ))
    }

    #[test]
    fn cache_dir_resolution_respects_precedence_and_fallbacks() {
        let override_env = env_from([
            (CACHE_DIR_ENV_VAR, "/custom/cache"),
            (XDG_CACHE_HOME_ENV_VAR, "/xdg/cache"),
            (HOME_ENV_VAR, "/home/alice"),
            (LOCALAPPDATA_ENV_VAR, "C:\\Users\\alice\\AppData\\Local"),
        ]);
        assert_eq!(
            resolve_cache_dir_with_env(&override_env, false),
            PathBuf::from("/custom/cache")
        );
        assert_eq!(
            resolve_cache_dir_with_env(&override_env, true),
            PathBuf::from("/custom/cache")
        );

        let xdg_env = env_from([
            (CACHE_DIR_ENV_VAR, "   "),
            (XDG_CACHE_HOME_ENV_VAR, "/xdg/cache"),
            (HOME_ENV_VAR, "/home/alice"),
        ]);
        assert_eq!(
            resolve_cache_dir_with_env(&xdg_env, false),
            PathBuf::from("/xdg/cache").join("agy-statusline")
        );

        let unix_default = env_from([(HOME_ENV_VAR, "/home/alice")]);
        assert_eq!(
            resolve_cache_dir_with_env(&unix_default, false),
            PathBuf::from("/home/alice/.cache/agy-statusline")
        );

        let win_default = env_from([(LOCALAPPDATA_ENV_VAR, "C:\\Users\\alice\\AppData\\Local")]);
        assert_eq!(
            resolve_cache_dir_with_env(&win_default, true),
            PathBuf::from("C:\\Users\\alice\\AppData\\Local")
                .join("agy-statusline")
                .join("cache")
        );

        let empty_env = env_from([(HOME_ENV_VAR, ""), (LOCALAPPDATA_ENV_VAR, "\t")]);
        let expected_temp = std::env::temp_dir().join(FALLBACK_TEMP_DIR_NAME);
        assert_eq!(resolve_cache_dir_with_env(&empty_env, false), expected_temp);
        assert_eq!(resolve_cache_dir_with_env(&empty_env, true), expected_temp);
    }

    #[test]
    fn cache_policy_defaults_match_specification() {
        let policy = CachePolicy::default();
        assert_eq!(policy.git_core_ttl_ms, 2_000);
        assert_eq!(policy.git_worktree_ttl_ms, 15_000);
        assert_eq!(policy.git_remote_ttl_ms, 15_000);
        assert_eq!(policy.subagents_tracker_ttl_ms, 86_400_000);
        assert_eq!(policy.negative_ttl_ms, 5_000);
    }

    #[test]
    fn key_hashing_is_deterministic_safe_and_distinct() {
        let k1 = cache_key_filename("git_core", "/repo/a");
        let k2 = cache_key_filename("git_core", "/repo/a");
        let k3 = cache_key_filename("git_core", "/repo/b");
        let k4 = cache_key_filename("git/remote:v1", "/repo/a");

        assert_eq!(k1, k2);
        assert_ne!(k1, k3);
        assert!(k1.starts_with("git_core-"));
        assert_eq!(
            Path::new(&k1).extension().and_then(OsStr::to_str),
            Some("json")
        );
        assert_eq!(k1.len(), "git_core-".len() + 32 + ".json".len());
        assert!(k4.starts_with("git_remote_v1-"));
    }

    #[test]
    fn positive_and_negative_ttl_and_clock_skew_work_deterministically() {
        let dir = unique_temp_dir("ttl");
        let cache = DiskCache::new(&dir);
        let t = 1_700_000_000_000_u64;

        cache
            .put_ok("git_core", "/repo", &"main".to_owned(), t, 2_000)
            .expect("put_ok should succeed");

        assert_eq!(
            cache.get::<String>("git_core", "/repo", t),
            CacheLookup::Hit("main".to_owned())
        );
        assert_eq!(
            cache.get::<String>("git_core", "/repo", t + 1_999),
            CacheLookup::Hit("main".to_owned())
        );
        assert_eq!(
            cache.get::<String>("git_core", "/repo", t + 2_000),
            CacheLookup::Miss
        );
        // Clock skew backward must not keep stale entries pinned.
        assert_eq!(
            cache.get::<String>("git_core", "/repo", t - 1),
            CacheLookup::Miss
        );

        cache
            .put_negative("git_core", "/broken", t, 5_000)
            .expect("put_negative should succeed");
        assert_eq!(
            cache.get::<String>("git_core", "/broken", t + 4_999),
            CacheLookup::NegativeHit
        );
        assert_eq!(
            cache.get::<String>("git_core", "/broken", t + 5_000),
            CacheLookup::Miss
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_or_incompatible_cache_files_recover_cleanly() {
        let dir = unique_temp_dir("corrupt");
        let cache = DiskCache::new(&dir);
        fs::create_dir_all(&dir).expect("create cache temp dir");

        let target = cache.entry_path("git_core", "/repo");
        fs::write(&target, b"{truncated").expect("write invalid json");
        assert_eq!(
            cache.get::<String>("git_core", "/repo", 1_000),
            CacheLookup::Miss
        );

        fs::write(
            &target,
            br#"{"schemaVersion":99,"writtenAtMs":900,"ttlMs":5000,"kind":"ok","value":"v"}"#,
        )
        .expect("write mismatched envelope version");
        assert_eq!(
            cache.get::<String>("git_core", "/repo", 1_000),
            CacheLookup::Miss
        );

        fs::write(
            &target,
            br#"{"schemaVersion":1,"writtenAtMs":900,"ttlMs":5000,"kind":"ok","value":null}"#,
        )
        .expect("write ok envelope with null value");
        assert_eq!(
            cache.get::<String>("git_core", "/repo", 1_000),
            CacheLookup::Miss
        );

        cache
            .put_ok("git_core", "/repo", &"recovered".to_owned(), 1_000, 2_000)
            .expect("atomic overwrite should recover cleanly");
        assert_eq!(
            cache.get::<String>("git_core", "/repo", 1_500),
            CacheLookup::Hit("recovered".to_owned())
        );

        // No leftover `.tmp` files should remain after atomic rename.
        let entries: Vec<_> = fs::read_dir(&dir)
            .expect("read cache dir")
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries.len(), 1);
        assert_ne!(
            Path::new(&entries[0]).extension().and_then(OsStr::to_str),
            Some("tmp")
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
