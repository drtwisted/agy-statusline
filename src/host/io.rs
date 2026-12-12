//! Symlink- and permission-preserving atomic host `settings.json` I/O and rotating backups.

use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};

/// Maximum symlink hops followed when resolving host settings or sidecar targets.
pub const MAX_SYMLINK_DEPTH: usize = 40;

/// Maximum number of `agy-statusline`-created sibling backups retained per target file.
pub const MAX_HOST_BACKUPS: usize = 5;

const BACKUP_MARKER: &str = ".agy-statusline.";
const BACKUP_SUFFIX: &str = ".bak";

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Failure returned while resolving, reading, backing up, or writing host JSON files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostIoError {
    /// Symlink chain exceeded [`MAX_SYMLINK_DEPTH`] hops.
    SymlinkCycle {
        /// Path whose symlink chain could not be resolved within the hop limit.
        path: PathBuf,
        /// Maximum symlink hops permitted.
        max_depth: usize,
    },
    /// Filesystem I/O failure while inspecting, reading, backing up, or replacing a file.
    Io {
        /// Path associated with the I/O failure.
        path: PathBuf,
        /// Underlying error description.
        message: String,
    },
    /// Existing file bytes were not valid JSON.
    ParseError {
        /// Path to the malformed JSON file.
        path: PathBuf,
        /// Underlying JSON parse error description.
        message: String,
    },
    /// Existing JSON parsed cleanly, but its root value was not a JSON object (`{ ... }`).
    RootNotObject {
        /// Path to the JSON file with a non-object root.
        path: PathBuf,
        /// JSON type name encountered at the root (e.g. `"array"`, `"boolean"`).
        found: &'static str,
    },
    /// JSON serialization failed.
    Serialize(String),
}

impl fmt::Display for HostIoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SymlinkCycle { path, max_depth } => write!(
                f,
                "symlink resolution exceeded max depth ({max_depth}) for {}",
                path.display()
            ),
            Self::Io { path, message } => {
                write!(f, "I/O error for {}: {message}", path.display())
            }
            Self::ParseError { path, message } => {
                write!(f, "invalid JSON in {}: {message}", path.display())
            }
            Self::RootNotObject { path, found } => write!(
                f,
                "expected JSON object root in {}, found {found}",
                path.display()
            ),
            Self::Serialize(message) => write!(f, "failed to serialize JSON: {message}"),
        }
    }
}

impl std::error::Error for HostIoError {}

/// Parsed Antigravity CLI `settings.json` state loaded via [`load_settings_document`].
#[derive(Debug, Clone, PartialEq)]
pub struct HostSettingsDocument {
    /// Caller-supplied path (possibly a symlink).
    pub path: PathBuf,
    /// Real destination path after resolving any symlink chain.
    pub resolved_path: PathBuf,
    /// Whether the resolved target currently exists on disk.
    pub exists: bool,
    /// Parsed JSON object map (`{}` when the file does not yet exist).
    pub root: Map<String, Value>,
    /// Exact raw file bytes read from disk (`None` when the file does not yet exist).
    pub raw_bytes: Option<Vec<u8>>,
}

/// Metadata returned after atomically persisting `settings.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostWriteOutcome {
    /// Real destination path written after resolving any symlink chain.
    pub resolved_path: PathBuf,
    /// Sibling timestamped backup created from the previous file contents, if the target existed.
    pub backup_path: Option<PathBuf>,
}

/// Resolves a symlink chain up to [`MAX_SYMLINK_DEPTH`] hops, supporting relative and dangling
/// final targets while rejecting symlink loops.
///
/// # Errors
///
/// Returns [`HostIoError::SymlinkCycle`] if resolution exceeds [`MAX_SYMLINK_DEPTH`] hops, or
/// [`HostIoError::Io`] if inspecting or reading a link fails for another reason.
pub fn resolve_symlink_target(path: &Path) -> Result<PathBuf, HostIoError> {
    let mut current = path.to_path_buf();

    for hops in 0..=MAX_SYMLINK_DEPTH {
        match fs::symlink_metadata(&current) {
            Ok(meta) if meta.file_type().is_symlink() => {
                if hops == MAX_SYMLINK_DEPTH {
                    return Err(HostIoError::SymlinkCycle {
                        path: path.to_path_buf(),
                        max_depth: MAX_SYMLINK_DEPTH,
                    });
                }
                let link_target = fs::read_link(&current).map_err(|err| HostIoError::Io {
                    path: current.clone(),
                    message: err.to_string(),
                })?;
                current = if link_target.is_absolute() {
                    link_target
                } else {
                    match current.parent() {
                        Some(parent) if !parent.as_os_str().is_empty() => parent.join(link_target),
                        _ => link_target,
                    }
                };
            }
            Ok(_) => return Ok(current),
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(current),
            Err(err) => {
                return Err(HostIoError::Io {
                    path: current,
                    message: err.to_string(),
                });
            }
        }
    }

    Err(HostIoError::SymlinkCycle {
        path: path.to_path_buf(),
        max_depth: MAX_SYMLINK_DEPTH,
    })
}

/// Loads and strictly validates Antigravity CLI's `settings.json` as a JSON object root.
///
/// - Missing files (including dangling symlinks whose destination does not yet exist) return an
///   empty [`HostSettingsDocument`] with `exists: false` without creating any files.
/// - Malformed JSON or non-object roots return [`HostIoError::ParseError`] or
///   [`HostIoError::RootNotObject`] without modifying disk.
///
/// # Errors
///
/// Returns [`HostIoError`] on symlink cycles, I/O read failures, invalid JSON, or non-object roots.
pub fn load_settings_document(path: &Path) -> Result<HostSettingsDocument, HostIoError> {
    let resolved_path = resolve_symlink_target(path)?;

    let bytes = match fs::read(&resolved_path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return Ok(HostSettingsDocument {
                path: path.to_path_buf(),
                resolved_path,
                exists: false,
                root: Map::new(),
                raw_bytes: None,
            });
        }
        Err(err) => {
            return Err(HostIoError::Io {
                path: resolved_path,
                message: err.to_string(),
            });
        }
    };

    let root = parse_json_object_bytes(&resolved_path, &bytes)?;

    Ok(HostSettingsDocument {
        path: path.to_path_buf(),
        resolved_path,
        exists: true,
        root,
        raw_bytes: Some(bytes),
    })
}

/// Atomically writes `root` to `path` while preserving symlinks, permissions, and rotating
/// timestamped sibling backups.
///
/// If an existing target file exists, its current bytes are validated as a JSON object (aborting
/// without mutation if invalid), copied to `<filename>.agy-statusline.<unix_ts>[.<seq>].bak`
/// preserving source permissions, and pruned so at most [`MAX_HOST_BACKUPS`] bridge backups
/// remain. User-created backups are never deleted.
///
/// # Errors
///
/// Returns [`HostIoError`] if symlink resolution fails, an existing target contains malformed
/// JSON or a non-object root, backup creation fails, serialization fails, or atomic write fails.
pub fn write_settings_document(
    path: &Path,
    root: &Map<String, Value>,
) -> Result<HostWriteOutcome, HostIoError> {
    write_settings_document_at(path, root, unix_timestamp_secs())
}

fn write_settings_document_at(
    path: &Path,
    root: &Map<String, Value>,
    unix_ts: u64,
) -> Result<HostWriteOutcome, HostIoError> {
    let resolved_path = resolve_symlink_target(path)?;

    let (existing_permissions, backup_path) = match fs::symlink_metadata(&resolved_path) {
        Ok(meta) => {
            let permissions = meta.permissions();
            let existing_bytes = fs::read(&resolved_path).map_err(|err| HostIoError::Io {
                path: resolved_path.clone(),
                message: err.to_string(),
            })?;
            let _ = parse_json_object_bytes(&resolved_path, &existing_bytes)?;
            let backup = create_rotating_backup(
                &resolved_path,
                &existing_bytes,
                Some(&permissions),
                unix_ts,
            )?;
            (Some(permissions), Some(backup))
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => (None, None),
        Err(err) => {
            return Err(HostIoError::Io {
                path: resolved_path,
                message: err.to_string(),
            });
        }
    };

    let encoded = serialize_pretty_object(root)?;
    atomic_write_preserving_permissions(&resolved_path, &encoded, existing_permissions)?;

    Ok(HostWriteOutcome {
        resolved_path,
        backup_path,
    })
}

pub(crate) fn parse_json_object_bytes(
    path: &Path,
    bytes: &[u8],
) -> Result<Map<String, Value>, HostIoError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|err| HostIoError::ParseError {
        path: path.to_path_buf(),
        message: err.to_string(),
    })?;

    match value {
        Value::Object(map) => Ok(map),
        other => Err(HostIoError::RootNotObject {
            path: path.to_path_buf(),
            found: json_type_name(&other),
        }),
    }
}

pub(crate) fn serialize_pretty_object(root: &Map<String, Value>) -> Result<Vec<u8>, HostIoError> {
    let mut encoded =
        serde_json::to_vec_pretty(root).map_err(|err| HostIoError::Serialize(err.to_string()))?;
    encoded.push(b'\n');
    Ok(encoded)
}

pub(crate) fn atomic_write_preserving_permissions(
    real_target: &Path,
    contents: &[u8],
    permissions: Option<Permissions>,
) -> Result<(), HostIoError> {
    let parent = parent_dir_or_dot(real_target);
    fs::create_dir_all(parent).map_err(|err| HostIoError::Io {
        path: parent.to_path_buf(),
        message: err.to_string(),
    })?;

    let base_name = file_name_str(real_target)?;
    let (temp_path, mut temp_file) = create_unique_temp_file(parent, &base_name)?;

    let write_result = (|| -> io::Result<()> {
        temp_file.write_all(contents)?;
        if let Some(perms) = permissions {
            temp_file.set_permissions(perms)?;
        }
        temp_file.sync_all()?;
        Ok(())
    })();

    drop(temp_file);

    if let Err(err) = write_result {
        let _ = fs::remove_file(&temp_path);
        return Err(HostIoError::Io {
            path: temp_path,
            message: err.to_string(),
        });
    }

    if let Err(err) = fs::rename(&temp_path, real_target) {
        let _ = fs::remove_file(&temp_path);
        return Err(HostIoError::Io {
            path: real_target.to_path_buf(),
            message: err.to_string(),
        });
    }

    Ok(())
}

fn create_unique_temp_file(parent: &Path, base_name: &str) -> Result<(PathBuf, File), HostIoError> {
    let pid = std::process::id();
    for _ in 0..10_000 {
        let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!("{base_name}.tmp.{pid}.{seq}"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(HostIoError::Io {
                    path: candidate,
                    message: err.to_string(),
                });
            }
        }
    }

    Err(HostIoError::Io {
        path: parent.to_path_buf(),
        message: String::from("unable to allocate unique temporary host file"),
    })
}

fn create_rotating_backup(
    real_target: &Path,
    original_bytes: &[u8],
    permissions: Option<&Permissions>,
    unix_ts: u64,
) -> Result<PathBuf, HostIoError> {
    let parent = parent_dir_or_dot(real_target);
    let base_name = file_name_str(real_target)?;

    let existing = list_bridge_backups(parent, &base_name)?;
    let max_seq_for_ts = existing
        .iter()
        .filter(|entry| entry.unix_ts == unix_ts)
        .map(|entry| entry.seq)
        .max();

    let start_seq = max_seq_for_ts.map_or(0, |seq| seq.saturating_add(1));
    let mut created_backup = None;

    for offset in 0..10_000_u64 {
        let seq = start_seq.saturating_add(offset);
        let candidate = parent.join(backup_filename(&base_name, unix_ts, seq));
        if try_write_new_backup(&candidate, original_bytes, permissions)? {
            created_backup = Some(candidate);
            break;
        }
    }

    let backup_path = created_backup.ok_or_else(|| HostIoError::Io {
        path: parent.to_path_buf(),
        message: String::from("unable to allocate unique host settings backup path"),
    })?;

    prune_old_bridge_backups(parent, &base_name)?;

    Ok(backup_path)
}

fn try_write_new_backup(
    candidate: &Path,
    bytes: &[u8],
    permissions: Option<&Permissions>,
) -> Result<bool, HostIoError> {
    let mut file = match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(candidate)
    {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => return Ok(false),
        Err(err) => {
            return Err(HostIoError::Io {
                path: candidate.to_path_buf(),
                message: err.to_string(),
            });
        }
    };

    let write_res = (|| -> io::Result<()> {
        file.write_all(bytes)?;
        if let Some(perms) = permissions {
            file.set_permissions(perms.clone())?;
        }
        file.sync_all()?;
        Ok(())
    })();
    drop(file);

    if let Err(err) = write_res {
        let _ = fs::remove_file(candidate);
        return Err(HostIoError::Io {
            path: candidate.to_path_buf(),
            message: err.to_string(),
        });
    }

    Ok(true)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BackupEntry {
    unix_ts: u64,
    seq: u64,
    path: PathBuf,
}

fn list_bridge_backups(parent: &Path, base_name: &str) -> Result<Vec<BackupEntry>, HostIoError> {
    let entries = fs::read_dir(parent).map_err(|err| HostIoError::Io {
        path: parent.to_path_buf(),
        message: err.to_string(),
    })?;

    let mut backups = Vec::new();
    for entry_res in entries {
        let entry = entry_res.map_err(|err| HostIoError::Io {
            path: parent.to_path_buf(),
            message: err.to_string(),
        })?;
        let file_name = entry.file_name();
        let Some(name_str) = file_name.to_str() else {
            continue;
        };
        if let Some((unix_ts, seq)) = parse_bridge_backup_name(base_name, name_str) {
            backups.push(BackupEntry {
                unix_ts,
                seq,
                path: entry.path(),
            });
        }
    }

    Ok(backups)
}

fn prune_old_bridge_backups(parent: &Path, base_name: &str) -> Result<(), HostIoError> {
    let mut backups = list_bridge_backups(parent, base_name)?;
    backups.sort_by(|a, b| (b.unix_ts, b.seq).cmp(&(a.unix_ts, a.seq)));

    for stale in backups.into_iter().skip(MAX_HOST_BACKUPS) {
        fs::remove_file(&stale.path).map_err(|err| HostIoError::Io {
            path: stale.path,
            message: err.to_string(),
        })?;
    }

    Ok(())
}

fn backup_filename(base_name: &str, unix_ts: u64, seq: u64) -> String {
    if seq == 0 {
        format!("{base_name}{BACKUP_MARKER}{unix_ts}{BACKUP_SUFFIX}")
    } else {
        format!("{base_name}{BACKUP_MARKER}{unix_ts}.{seq}{BACKUP_SUFFIX}")
    }
}

fn parse_bridge_backup_name(base_name: &str, file_name: &str) -> Option<(u64, u64)> {
    let rest = file_name
        .strip_prefix(base_name)?
        .strip_prefix(BACKUP_MARKER)?
        .strip_suffix(BACKUP_SUFFIX)?;

    if let Some((ts_str, seq_str)) = rest.split_once('.') {
        if !is_ascii_digits(ts_str) || !is_ascii_digits(seq_str) {
            return None;
        }
        let unix_ts = ts_str.parse::<u64>().ok()?;
        let seq = seq_str.parse::<u64>().ok()?;
        (seq >= 1).then_some((unix_ts, seq))
    } else if is_ascii_digits(rest) {
        let unix_ts = rest.parse::<u64>().ok()?;
        Some((unix_ts, 0))
    } else {
        None
    }
}

fn is_ascii_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn parent_dir_or_dot(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

fn file_name_str(path: &Path) -> Result<String, HostIoError> {
    let name: &OsStr = path.file_name().ok_or_else(|| HostIoError::Io {
        path: path.to_path_buf(),
        message: format!("path has no file name component: {}", path.display()),
    })?;
    Ok(name.to_string_lossy().into_owned())
}

const fn json_type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

pub(crate) fn unix_timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy_statusline_host_io_test_{name}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn missing_file_loads_empty_without_creating_files() {
        let dir = temp_dir("missing");
        let target = dir.join("nested/settings.json");

        let doc = load_settings_document(&target).expect("missing file should load cleanly");
        assert!(!doc.exists);
        assert!(doc.root.is_empty());
        assert_eq!(doc.raw_bytes, None);
        assert_eq!(doc.resolved_path, target);
        assert!(!target.exists());
        assert!(!dir.join("nested").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_json_and_non_object_roots_abort_without_mutation() {
        let dir = temp_dir("invalid_json");
        let malformed_path = dir.join("malformed.json");
        let malformed_bytes = b"{ \"statusLine\": ";
        fs::write(&malformed_path, malformed_bytes).expect("write malformed fixture");

        let load_err = load_settings_document(&malformed_path).expect_err("malformed must error");
        assert!(matches!(load_err, HostIoError::ParseError { .. }));
        assert_eq!(
            fs::read(&malformed_path).expect("read malformed after load"),
            malformed_bytes
        );

        let write_err = write_settings_document(&malformed_path, &Map::new())
            .expect_err("write over malformed must error");
        assert!(matches!(write_err, HostIoError::ParseError { .. }));
        assert_eq!(
            fs::read(&malformed_path).expect("read malformed after write"),
            malformed_bytes
        );

        let array_path = dir.join("array.json");
        let array_bytes = b"[1, 2, 3]";
        fs::write(&array_path, array_bytes).expect("write array fixture");

        let root_err = load_settings_document(&array_path).expect_err("array root must error");
        assert!(matches!(
            root_err,
            HostIoError::RootNotObject { found: "array", .. }
        ));
        assert_eq!(
            fs::read(&array_path).expect("read array after load"),
            array_bytes
        );

        let write_root_err = write_settings_document(&array_path, &Map::new())
            .expect_err("write over array root must error");
        assert!(matches!(
            write_root_err,
            HostIoError::RootNotObject { found: "array", .. }
        ));
        assert_eq!(
            fs::read(&array_path).expect("read array after write"),
            array_bytes
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unrelated_keys_survive_round_trip_writes_verbatim() {
        let dir = temp_dir("preserve_keys");
        let target = dir.join("settings.json");

        let initial = json!({
            "theme": "solarized",
            "telemetry": false,
            "maxRetries": 7,
            "nested": {
                "items": ["alpha", 42, true, null],
                "deep": { "flag": true }
            },
            "statusLine": {
                "type": "command",
                "command": "old-cmd"
            }
        });
        fs::write(
            &target,
            serde_json::to_vec_pretty(&initial).expect("serialize initial"),
        )
        .expect("write initial settings");

        let mut doc = load_settings_document(&target).expect("load existing settings");
        doc.root.insert(
            String::from("statusLine"),
            json!({
                "type": "command",
                "command": "agy-statusline",
                "enabled": true
            }),
        );
        write_settings_document_at(&target, &doc.root, 1_700_000_000)
            .expect("write updated settings");

        let reloaded = load_settings_document(&target).expect("reload updated settings");
        assert_eq!(reloaded.root.get("theme"), initial.get("theme"));
        assert_eq!(reloaded.root.get("telemetry"), initial.get("telemetry"));
        assert_eq!(reloaded.root.get("maxRetries"), initial.get("maxRetries"));
        assert_eq!(reloaded.root.get("nested"), initial.get("nested"));
        assert_eq!(
            reloaded.root.get("statusLine"),
            Some(&json!({
                "type": "command",
                "command": "agy-statusline",
                "enabled": true
            }))
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn relative_and_dangling_symlinks_resolve_and_preserve_0600_permissions() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let dir = temp_dir("symlinks_and_perms");
        let real_dir = dir.join("dotfiles");
        fs::create_dir_all(&real_dir).expect("create dotfiles dir");

        let symlink_path = dir.join("settings.json");
        let relative_target = Path::new("dotfiles/agy-settings.json");
        symlink(relative_target, &symlink_path).expect("create relative dangling symlink");

        let dangling = load_settings_document(&symlink_path).expect("load dangling symlink");
        assert!(!dangling.exists);
        assert_eq!(dangling.resolved_path, real_dir.join("agy-settings.json"));

        let mut root = Map::new();
        root.insert(String::from("theme"), json!("dark"));
        let first = write_settings_document_at(&symlink_path, &root, 1_700_000_001)
            .expect("create target via dangling symlink");
        assert_eq!(first.resolved_path, real_dir.join("agy-settings.json"));
        assert_eq!(first.backup_path, None);

        let real_target = real_dir.join("agy-settings.json");
        fs::set_permissions(&real_target, Permissions::from_mode(0o600))
            .expect("set 0600 permissions");

        root.insert(String::from("updated"), json!(true));
        let second = write_settings_document_at(&symlink_path, &root, 1_700_000_002)
            .expect("update target via symlink");
        let backup = second.backup_path.expect("backup must be created");

        assert!(
            fs::symlink_metadata(&symlink_path)
                .expect("symlink metadata")
                .file_type()
                .is_symlink(),
            "settings.json must remain a symlink"
        );
        let target_mode = fs::metadata(&real_target)
            .expect("target metadata")
            .permissions()
            .mode()
            & 0o777;
        let backup_mode = fs::metadata(&backup)
            .expect("backup metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(target_mode, 0o600);
        assert_eq!(backup_mode, 0o600);

        let leftover_temps: Vec<_> = fs::read_dir(&real_dir)
            .expect("read real_dir")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp."))
            .collect();
        assert!(leftover_temps.is_empty(), "no temp files should remain");

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_cycle_aborts_safely() {
        use std::os::unix::fs::symlink;

        let dir = temp_dir("symlink_cycle");
        let a = dir.join("a.json");
        let b = dir.join("b.json");
        symlink(&b, &a).expect("symlink a -> b");
        symlink(&a, &b).expect("symlink b -> a");

        let load_err = load_settings_document(&a).expect_err("cycle must fail on load");
        assert!(matches!(
            load_err,
            HostIoError::SymlinkCycle {
                max_depth: MAX_SYMLINK_DEPTH,
                ..
            }
        ));

        let write_err =
            write_settings_document(&a, &Map::new()).expect_err("cycle must fail on write");
        assert!(matches!(
            write_err,
            HostIoError::SymlinkCycle {
                max_depth: MAX_SYMLINK_DEPTH,
                ..
            }
        ));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rapid_same_second_writes_produce_distinct_backups() {
        let dir = temp_dir("same_second");
        let target = dir.join("settings.json");
        fs::write(&target, b"{\"step\":0}\n").expect("seed initial settings");

        let mut root = Map::new();
        root.insert(String::from("step"), json!(1));
        let first = write_settings_document_at(&target, &root, 1_700_000_100)
            .expect("first same-second write");
        let backup1 = first.backup_path.expect("first backup");

        root.insert(String::from("step"), json!(2));
        let second = write_settings_document_at(&target, &root, 1_700_000_100)
            .expect("second same-second write");
        let backup2 = second.backup_path.expect("second backup");

        assert_ne!(backup1, backup2);
        assert_eq!(
            backup1.file_name().and_then(OsStr::to_str),
            Some("settings.json.agy-statusline.1700000100.bak")
        );
        assert_eq!(
            backup2.file_name().and_then(OsStr::to_str),
            Some("settings.json.agy-statusline.1700000100.1.bak")
        );
        assert_eq!(fs::read_to_string(&backup1).unwrap(), "{\"step\":0}\n");
        assert!(
            fs::read_to_string(&backup2)
                .unwrap()
                .contains("\"step\": 1")
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backup_rotation_retains_latest_five_without_touching_user_backups() {
        let dir = temp_dir("rotation");
        let target = dir.join("settings.json");
        let user_backup = dir.join("settings.json.bak");
        let user_manual_backup = dir.join("settings.json.agy-statusline.manual.bak");
        fs::write(&target, b"{\"write\":0}\n").expect("seed settings");
        fs::write(&user_backup, b"user-backup").expect("seed user backup");
        fs::write(&user_manual_backup, b"manual-backup").expect("seed manual backup");

        for step in 1..=7_u64 {
            let mut root = Map::new();
            root.insert(String::from("write"), json!(step));
            write_settings_document_at(&target, &root, 1_700_001_000 + step)
                .expect("write rotated update");
        }

        let mut remaining_bridge_backups: Vec<String> = fs::read_dir(&dir)
            .expect("read dir")
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                parse_bridge_backup_name("settings.json", &name).map(|_| name)
            })
            .collect();
        remaining_bridge_backups.sort();

        assert_eq!(
            remaining_bridge_backups,
            vec![
                "settings.json.agy-statusline.1700001003.bak",
                "settings.json.agy-statusline.1700001004.bak",
                "settings.json.agy-statusline.1700001005.bak",
                "settings.json.agy-statusline.1700001006.bak",
                "settings.json.agy-statusline.1700001007.bak",
            ]
        );
        assert_eq!(fs::read_to_string(&user_backup).unwrap(), "user-backup");
        assert_eq!(
            fs::read_to_string(&user_manual_backup).unwrap(),
            "manual-backup"
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
