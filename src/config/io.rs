//! Symlink-preserving atomic configuration persistence, migrations, and Safe Config Recovery.

use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::migrate::{MigrationError, migrate_raw_value};
use super::schema::Config;

/// ASCII-safe warning badge surfaced in piped `statusLine` mode when config loading degrades.
pub const DEGRADED_CONFIG_BADGE: &str = "[!CFG]";

const MAX_SYMLINK_DEPTH: usize = 40;
static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Result of loading a configuration file from disk without panicking.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigLoadResult {
    /// Loaded configuration, or [`Config::default()`] when missing or degraded.
    pub config: Config,
    /// Configuration file path that was inspected.
    pub path: PathBuf,
    /// Load lifecycle outcome (healthy, default new file, migrated, or degraded).
    pub status: ConfigStatus,
}

/// Lifecycle status returned by [`load_config`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigStatus {
    /// Existing configuration loaded and validated cleanly at the current schema version.
    Healthy,
    /// No configuration file existed on disk; in-memory defaults are used without writing.
    DefaultNewFile,
    /// Legacy configuration was backed up and atomically upgraded to the current schema version.
    Migrated {
        /// Schema version found prior to migration (`0` for unversioned/v0 payloads).
        from_version: u32,
        /// Sibling pre-migration backup path containing the exact original bytes.
        backup_path: PathBuf,
    },
    /// Existing configuration could not be read, parsed, migrated, or validated.
    Degraded(ConfigDiagnostic),
}

impl ConfigStatus {
    /// Returns `true` when loading entered Safe Config Recovery degraded mode.
    #[must_use]
    pub const fn is_degraded(&self) -> bool {
        matches!(self, Self::Degraded(_))
    }

    /// Returns [`DEGRADED_CONFIG_BADGE`] when degraded, or `None` otherwise.
    #[must_use]
    pub const fn piped_badge(&self) -> Option<&'static str> {
        match self {
            Self::Degraded(diag) => Some(diag.piped_badge),
            Self::Healthy | Self::DefaultNewFile | Self::Migrated { .. } => None,
        }
    }
}

/// Category of failure that triggered Safe Config Recovery (`ConfigStatus::Degraded`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigDiagnosticKind {
    /// Filesystem read, metadata, symlink-loop, or migration-persistence I/O error.
    IoError,
    /// File contents were not valid JSON.
    ParseError,
    /// JSON parsed but failed schema or structural validation.
    ValidationError,
    /// File declared a `schemaVersion` newer than supported by this binary.
    UnsupportedVersion {
        /// Schema version found in the file.
        found: u64,
        /// Maximum schema version supported by this binary.
        max_supported: u32,
    },
}

/// Structured diagnostic describing why configuration loading or overwrite protection triggered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigDiagnostic {
    /// Configuration path associated with the failure.
    pub path: PathBuf,
    /// Structured error classification.
    pub kind: ConfigDiagnosticKind,
    /// Human-readable description of the failure.
    pub message: String,
    /// Indicates explicit user confirmation is required before overwriting the existing file.
    pub requires_overwrite_confirmation: bool,
    /// ASCII-safe warning badge for piped `statusLine` output (`"[!CFG]"`).
    pub piped_badge: &'static str,
}

impl ConfigDiagnostic {
    fn new(path: PathBuf, kind: ConfigDiagnosticKind, message: impl Into<String>) -> Self {
        Self {
            path,
            kind,
            message: message.into(),
            requires_overwrite_confirmation: true,
            piped_badge: DEGRADED_CONFIG_BADGE,
        }
    }
}

impl fmt::Display for ConfigDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {}: {}",
            self.piped_badge,
            self.path.display(),
            self.message
        )
    }
}

/// Options controlling [`save_config`] behavior when the destination file is corrupt or unsupported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SaveOptions {
    /// When `true`, copies an existing corrupt/unreadable/unsupported file to a
    /// `.corrupt.<timestamp>.bak` sibling before atomically replacing it.
    pub allow_overwrite_corrupt: bool,
}

/// Successful persistence metadata returned by [`save_config`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveOutcome {
    /// Real destination file path written (after resolving any symlink chain).
    pub path: PathBuf,
    /// Path to the `.corrupt.<timestamp>.bak` backup created before overwriting a broken file.
    pub backup_path: Option<PathBuf>,
}

/// Failure returned by [`save_config`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// Existing file is corrupt, unreadable, or from an unsupported version and
    /// `allow_overwrite_corrupt` was `false`.
    OverwriteConfirmationRequired(ConfigDiagnostic),
    /// Symlink chain exceeded [`MAX_SYMLINK_DEPTH`] hops.
    SymlinkCycle {
        /// Path where symlink resolution failed.
        path: PathBuf,
        /// Maximum symlink hops permitted.
        max_depth: usize,
    },
    /// Filesystem I/O failure while resolving, backing up, or writing the configuration.
    Io {
        /// Path associated with the I/O failure.
        path: PathBuf,
        /// Underlying error description.
        message: String,
    },
    /// Configuration failed JSON serialization.
    Serialize(String),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OverwriteConfirmationRequired(diag) => write!(
                f,
                "refusing to overwrite damaged configuration at {} without confirmation: {}",
                diag.path.display(),
                diag.message
            ),
            Self::SymlinkCycle { path, max_depth } => write!(
                f,
                "symlink resolution exceeded max depth ({max_depth}) for {}",
                path.display()
            ),
            Self::Io { path, message } => {
                write!(f, "I/O error writing {}: {message}", path.display())
            }
            Self::Serialize(message) => write!(f, "failed to serialize configuration: {message}"),
        }
    }
}

impl std::error::Error for SaveError {}

/// Loads and validates a configuration file without panicking or mutating invalid files.
///
/// - Missing files (including dangling symlinks whose targets do not yet exist) return
///   [`ConfigStatus::DefaultNewFile`] with [`Config::default()`] and create no files on disk.
/// - Legacy `v0`/unversioned files are backed up to `<file>.v<old>.bak` (or timestamped sibling)
///   before atomically persisting the migrated `schemaVersion: 1` file.
/// - Unreadable, malformed, invalid, or unsupported-version files are left untouched and return
///   [`ConfigStatus::Degraded`] with [`Config::default()`] and [`DEGRADED_CONFIG_BADGE`].
#[must_use]
pub fn load_config(path: &Path) -> ConfigLoadResult {
    let real_target = match resolve_symlink_target(path) {
        Ok(target) => target,
        Err(err) => {
            return degraded_result(
                path,
                ConfigDiagnosticKind::IoError,
                format!("failed to resolve config path: {err}"),
            );
        }
    };

    let bytes = match fs::read(&real_target) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return ConfigLoadResult {
                config: Config::default(),
                path: path.to_path_buf(),
                status: ConfigStatus::DefaultNewFile,
            };
        }
        Err(err) => {
            return degraded_result(
                path,
                ConfigDiagnosticKind::IoError,
                format!("failed to read config file: {err}"),
            );
        }
    };

    let (config, from_version, migrated) = match parse_and_migrate_bytes(&bytes) {
        Ok(parsed) => parsed,
        Err((kind, message)) => return degraded_result(path, kind, message),
    };

    if !migrated {
        return ConfigLoadResult {
            config,
            path: path.to_path_buf(),
            status: ConfigStatus::Healthy,
        };
    }

    let backup_path = match write_migration_backup(&real_target, from_version, &bytes) {
        Ok(backup) => backup,
        Err(err) => {
            return degraded_result(
                path,
                ConfigDiagnosticKind::IoError,
                format!("failed to create pre-migration backup: {err}"),
            );
        }
    };

    let json_bytes = match serialize_pretty_json(&config) {
        Ok(encoded) => encoded,
        Err(err) => {
            return degraded_result(
                path,
                ConfigDiagnosticKind::IoError,
                format!("failed to serialize migrated config: {err}"),
            );
        }
    };

    if let Err(err) = atomic_write_file(&real_target, &json_bytes) {
        return degraded_result(
            path,
            ConfigDiagnosticKind::IoError,
            format!("failed to persist migrated config: {err}"),
        );
    }

    ConfigLoadResult {
        config,
        path: path.to_path_buf(),
        status: ConfigStatus::Migrated {
            from_version,
            backup_path,
        },
    }
}

/// Atomically persists `config` while preserving any symlink chain at `path`.
///
/// If an existing target file is unreadable, malformed, or uses an unsupported future schema
/// version, `save_config` refuses to overwrite it unless `options.allow_overwrite_corrupt` is
/// `true`, in which case it writes a `<file>.corrupt.<timestamp>.bak` backup before replacing the
/// target atomically.
///
/// # Errors
///
/// Returns [`SaveError`] if symlink resolution hits a cycle, overwrite confirmation is required
/// for an existing broken file, serialization fails, or a filesystem I/O error occurs.
pub fn save_config(
    path: &Path,
    config: &Config,
    options: SaveOptions,
) -> Result<SaveOutcome, SaveError> {
    let real_target = resolve_symlink_target(path).map_err(|err| map_symlink_error(path, err))?;

    let backup_path = match inspect_existing_target(path, &real_target) {
        ExistingTargetState::Missing => None,
        ExistingTargetState::Valid => None,
        ExistingTargetState::Damaged {
            diagnostic,
            raw_bytes,
        } => {
            if !options.allow_overwrite_corrupt {
                return Err(SaveError::OverwriteConfirmationRequired(diagnostic));
            }
            let Some(bytes) = raw_bytes else {
                return Err(SaveError::Io {
                    path: real_target,
                    message: diagnostic.message,
                });
            };
            let backup =
                write_corrupt_backup(&real_target, &bytes).map_err(|err| SaveError::Io {
                    path: real_target.clone(),
                    message: format!("failed to write corrupt config backup: {err}"),
                })?;
            Some(backup)
        }
    };

    let json_bytes = serialize_pretty_json(config).map_err(SaveError::Serialize)?;
    atomic_write_file(&real_target, &json_bytes).map_err(|err| SaveError::Io {
        path: real_target.clone(),
        message: err.to_string(),
    })?;

    Ok(SaveOutcome {
        path: real_target,
        backup_path,
    })
}

enum ExistingTargetState {
    Missing,
    Valid,
    Damaged {
        diagnostic: ConfigDiagnostic,
        raw_bytes: Option<Vec<u8>>,
    },
}

fn inspect_existing_target(requested_path: &Path, real_target: &Path) -> ExistingTargetState {
    match fs::symlink_metadata(real_target) {
        Ok(_) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => return ExistingTargetState::Missing,
        Err(err) => {
            return ExistingTargetState::Damaged {
                diagnostic: ConfigDiagnostic::new(
                    requested_path.to_path_buf(),
                    ConfigDiagnosticKind::IoError,
                    format!("failed to inspect existing config: {err}"),
                ),
                raw_bytes: None,
            };
        }
    }

    let bytes = match fs::read(real_target) {
        Ok(bytes) => bytes,
        Err(err) => {
            return ExistingTargetState::Damaged {
                diagnostic: ConfigDiagnostic::new(
                    requested_path.to_path_buf(),
                    ConfigDiagnosticKind::IoError,
                    format!("failed to read existing config: {err}"),
                ),
                raw_bytes: None,
            };
        }
    };

    match parse_and_migrate_bytes(&bytes) {
        Ok(_) => ExistingTargetState::Valid,
        Err((kind, message)) => ExistingTargetState::Damaged {
            diagnostic: ConfigDiagnostic::new(requested_path.to_path_buf(), kind, message),
            raw_bytes: Some(bytes),
        },
    }
}

fn parse_and_migrate_bytes(
    bytes: &[u8],
) -> Result<(Config, u32, bool), (ConfigDiagnosticKind, String)> {
    let raw_value: Value = serde_json::from_slice(bytes).map_err(|err| {
        (
            ConfigDiagnosticKind::ParseError,
            format!("invalid JSON: {err}"),
        )
    })?;

    let outcome = migrate_raw_value(raw_value).map_err(|err| match err {
        MigrationError::UnsupportedVersion {
            found,
            max_supported,
        } => (
            ConfigDiagnosticKind::UnsupportedVersion {
                found,
                max_supported,
            },
            err.to_string(),
        ),
        MigrationError::RootNotObject { .. } | MigrationError::InvalidSchemaVersion { .. } => {
            (ConfigDiagnosticKind::ValidationError, err.to_string())
        }
    })?;

    let from_version = outcome.from_version;
    let migrated = outcome.migrated;
    let config: Config = serde_json::from_value(outcome.value).map_err(|err| {
        (
            ConfigDiagnosticKind::ValidationError,
            format!("schema validation failed: {err}"),
        )
    })?;

    Ok((config, from_version, migrated))
}

fn degraded_result(path: &Path, kind: ConfigDiagnosticKind, message: String) -> ConfigLoadResult {
    ConfigLoadResult {
        config: Config::default(),
        path: path.to_path_buf(),
        status: ConfigStatus::Degraded(ConfigDiagnostic::new(path.to_path_buf(), kind, message)),
    }
}

/// Resolves a symlink chain up to [`MAX_SYMLINK_DEPTH`] hops, supporting dangling targets.
fn resolve_symlink_target(path: &Path) -> io::Result<PathBuf> {
    let mut current = path.to_path_buf();

    for hops in 0..=MAX_SYMLINK_DEPTH {
        match fs::symlink_metadata(&current) {
            Ok(meta) if meta.file_type().is_symlink() => {
                if hops == MAX_SYMLINK_DEPTH {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!(
                            "symlink resolution exceeded max depth ({MAX_SYMLINK_DEPTH}) for {}",
                            path.display()
                        ),
                    ));
                }
                let link_target = fs::read_link(&current)?;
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
            Err(err) => return Err(err),
        }
    }

    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        format!(
            "symlink resolution exceeded max depth ({MAX_SYMLINK_DEPTH}) for {}",
            path.display()
        ),
    ))
}

fn map_symlink_error(requested_path: &Path, err: io::Error) -> SaveError {
    if err.kind() == io::ErrorKind::InvalidInput {
        SaveError::SymlinkCycle {
            path: requested_path.to_path_buf(),
            max_depth: MAX_SYMLINK_DEPTH,
        }
    } else {
        SaveError::Io {
            path: requested_path.to_path_buf(),
            message: err.to_string(),
        }
    }
}

fn serialize_pretty_json(config: &Config) -> Result<Vec<u8>, String> {
    let mut encoded = serde_json::to_vec_pretty(config).map_err(|err| err.to_string())?;
    encoded.push(b'\n');
    Ok(encoded)
}

fn atomic_write_file(real_target: &Path, contents: &[u8]) -> io::Result<()> {
    let parent = parent_dir_or_dot(real_target);
    fs::create_dir_all(parent)?;

    let file_name = file_name_str(real_target)?;
    let (temp_path, mut temp_file) = create_unique_temp_file(parent, &file_name)?;

    let write_result = (|| -> io::Result<()> {
        temp_file.write_all(contents)?;
        temp_file.sync_all()?;
        Ok(())
    })();

    drop(temp_file);

    if let Err(err) = write_result {
        let _ = fs::remove_file(&temp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&temp_path, real_target) {
        let _ = fs::remove_file(&temp_path);
        return Err(err);
    }

    Ok(())
}

fn create_unique_temp_file(parent: &Path, base_name: &str) -> io::Result<(PathBuf, File)> {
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
            Err(err) => return Err(err),
        }
    }

    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "unable to allocate unique temporary config file",
    ))
}

fn write_migration_backup(
    real_target: &Path,
    from_version: u32,
    original_bytes: &[u8],
) -> io::Result<PathBuf> {
    let parent = parent_dir_or_dot(real_target);
    let file_name = file_name_str(real_target)?;
    let preferred = parent.join(format!("{file_name}.v{from_version}.bak"));

    if let Some(path) = try_write_new_backup(&preferred, original_bytes)? {
        return Ok(path);
    }

    let ts = unix_timestamp_secs();
    let timestamped = parent.join(format!("{file_name}.v{from_version}.{ts}.bak"));
    if let Some(path) = try_write_new_backup(&timestamped, original_bytes)? {
        return Ok(path);
    }

    for counter in 1..=10_000_u32 {
        let candidate = parent.join(format!("{file_name}.v{from_version}.{ts}.{counter}.bak"));
        if let Some(path) = try_write_new_backup(&candidate, original_bytes)? {
            return Ok(path);
        }
    }

    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "unable to allocate unique pre-migration backup path",
    ))
}

fn write_corrupt_backup(real_target: &Path, original_bytes: &[u8]) -> io::Result<PathBuf> {
    let parent = parent_dir_or_dot(real_target);
    let file_name = file_name_str(real_target)?;
    let ts = unix_timestamp_secs();

    let primary = parent.join(format!("{file_name}.corrupt.{ts}.bak"));
    if let Some(path) = try_write_new_backup(&primary, original_bytes)? {
        return Ok(path);
    }

    for counter in 1..=10_000_u32 {
        let candidate = parent.join(format!("{file_name}.corrupt.{ts}.{counter}.bak"));
        if let Some(path) = try_write_new_backup(&candidate, original_bytes)? {
            return Ok(path);
        }
    }

    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "unable to allocate unique corrupt config backup path",
    ))
}

fn try_write_new_backup(candidate: &Path, bytes: &[u8]) -> io::Result<Option<PathBuf>> {
    let mut file = match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(candidate)
    {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => return Ok(None),
        Err(err) => return Err(err),
    };

    let write_res = (|| -> io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    drop(file);

    if let Err(err) = write_res {
        let _ = fs::remove_file(candidate);
        return Err(err);
    }

    Ok(Some(candidate.to_path_buf()))
}

fn parent_dir_or_dot(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

fn file_name_str(path: &Path) -> io::Result<String> {
    let name: &OsStr = path.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("path has no file name component: {}", path.display()),
        )
    })?;
    Ok(name.to_string_lossy().into_owned())
}

fn unix_timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy_statusline_io_test_{name}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn missing_file_enters_healthy_zero_config_without_writing() {
        let dir = temp_dir("missing");
        let cfg_path = dir.join("nested/settings.json");

        let result = load_config(&cfg_path);
        assert_eq!(result.status, ConfigStatus::DefaultNewFile);
        assert!(!result.status.is_degraded());
        assert_eq!(result.status.piped_badge(), None);
        assert_eq!(result.config, Config::default());
        assert!(!cfg_path.exists());
        assert!(!dir.join("nested").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn directory_target_degrades_non_destructively() {
        let dir = temp_dir("dir_target");
        let result = load_config(&dir);

        assert!(result.status.is_degraded());
        assert_eq!(result.status.piped_badge(), Some(DEGRADED_CONFIG_BADGE));
        assert_eq!(DEGRADED_CONFIG_BADGE, "[!CFG]");
        match result.status {
            ConfigStatus::Degraded(diag) => {
                assert_eq!(diag.kind, ConfigDiagnosticKind::IoError);
                assert!(diag.requires_overwrite_confirmation);
                assert_eq!(diag.piped_badge, "[!CFG]");
            }
            other => panic!("expected degraded status, got {other:?}"),
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_cycle_is_bounded_on_load_and_save() {
        use std::os::unix::fs::symlink;

        let dir = temp_dir("symlink_cycle");
        let a = dir.join("a.json");
        let b = dir.join("b.json");
        symlink(&b, &a).expect("symlink a -> b");
        symlink(&a, &b).expect("symlink b -> a");

        let loaded = load_config(&a);
        assert!(matches!(
            loaded.status,
            ConfigStatus::Degraded(ConfigDiagnostic {
                kind: ConfigDiagnosticKind::IoError,
                ..
            })
        ));

        let saved = save_config(&a, &Config::default(), SaveOptions::default());
        assert!(matches!(
            saved,
            Err(SaveError::SymlinkCycle {
                max_depth: MAX_SYMLINK_DEPTH,
                ..
            })
        ));

        let _ = fs::remove_dir_all(&dir);
    }
}
