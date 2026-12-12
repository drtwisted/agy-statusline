//! Atomic displaced-hook sidecar store (`host-displaced-hooks.json`).

use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::io::{
    HostIoError, atomic_write_preserving_permissions, parse_json_object_bytes,
    resolve_symlink_target,
};

/// Current schema version for `host-displaced-hooks.json`.
pub const SIDECAR_SCHEMA_VERSION: u32 = 1;

const fn default_schema_version() -> u32 {
    SIDECAR_SCHEMA_VERSION
}

/// Identifies which Antigravity CLI hook slot a displaced-hook snapshot belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SidecarHookSlot {
    /// The `statusLine` hook block in `settings.json`.
    StatusLine,
    /// The `title` hook block in `settings.json`.
    Title,
}

/// Snapshot of a user-configured external hook block displaced when installing `agy-statusline`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplacedHookSnapshot {
    /// Unix epoch timestamp (seconds) when the hook was displaced.
    pub displaced_at_unix: u64,
    /// Exact raw JSON block preserved from Antigravity CLI's `settings.json`.
    pub original_block: Value,
}

/// Persistent sidecar store (`host-displaced-hooks.json`) tracking displaced `statusLine` and
/// `title` blocks independently.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplacedHooksStore {
    /// Sidecar document schema version.
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Displaced `statusLine` hook snapshot, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_line: Option<DisplacedHookSnapshot>,
    /// Displaced `title` hook snapshot, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<DisplacedHookSnapshot>,
}

impl Default for DisplacedHooksStore {
    fn default() -> Self {
        Self {
            schema_version: SIDECAR_SCHEMA_VERSION,
            status_line: None,
            title: None,
        }
    }
}

impl DisplacedHooksStore {
    /// Returns the displaced snapshot stored for `slot`, if any.
    #[must_use]
    pub const fn slot(&self, slot: SidecarHookSlot) -> Option<&DisplacedHookSnapshot> {
        match slot {
            SidecarHookSlot::StatusLine => self.status_line.as_ref(),
            SidecarHookSlot::Title => self.title.as_ref(),
        }
    }

    /// Sets or replaces the displaced snapshot for `slot`.
    pub fn set_slot(&mut self, slot: SidecarHookSlot, snapshot: DisplacedHookSnapshot) {
        match slot {
            SidecarHookSlot::StatusLine => self.status_line = Some(snapshot),
            SidecarHookSlot::Title => self.title = Some(snapshot),
        }
    }

    /// Clears the displaced snapshot for `slot`, returning the previous entry if present.
    pub fn clear_slot(&mut self, slot: SidecarHookSlot) -> Option<DisplacedHookSnapshot> {
        match slot {
            SidecarHookSlot::StatusLine => self.status_line.take(),
            SidecarHookSlot::Title => self.title.take(),
        }
    }
}

/// Loads `host-displaced-hooks.json` without creating files on disk when absent.
///
/// # Errors
///
/// Returns [`HostIoError`] if symlink resolution fails, reading an existing file fails, or the
/// existing file contains malformed JSON or a non-object root.
pub fn load_displaced_hooks(sidecar_path: &Path) -> Result<DisplacedHooksStore, HostIoError> {
    let resolved_path = resolve_symlink_target(sidecar_path)?;
    load_displaced_hooks_from_resolved(&resolved_path).map(|(store, _)| store)
}

/// Atomically saves a displaced hook `snapshot` for `slot` into `sidecar_path`, preserving
/// existing permissions and the other hook slot.
///
/// # Errors
///
/// Returns [`HostIoError`] if symlink resolution fails, an existing sidecar file is malformed,
/// serialization fails, or atomic persistence fails.
pub fn save_displaced_hook(
    sidecar_path: &Path,
    slot: SidecarHookSlot,
    snapshot: DisplacedHookSnapshot,
) -> Result<(), HostIoError> {
    let resolved_path = resolve_symlink_target(sidecar_path)?;
    let (mut store, existing_permissions) = load_displaced_hooks_from_resolved(&resolved_path)?;
    store.set_slot(slot, snapshot);

    let encoded = serialize_store(&store)?;
    atomic_write_preserving_permissions(&resolved_path, &encoded, existing_permissions)
}

/// Atomically clears the displaced hook entry for `slot` in `sidecar_path`, preserving the other
/// hook slot and existing permissions.
///
/// If `sidecar_path` does not exist, returns `Ok(())` without creating any file on disk.
///
/// # Errors
///
/// Returns [`HostIoError`] if symlink resolution fails, an existing sidecar file is malformed,
/// serialization fails, or atomic persistence fails.
pub fn clear_displaced_hook(sidecar_path: &Path, slot: SidecarHookSlot) -> Result<(), HostIoError> {
    let resolved_path = resolve_symlink_target(sidecar_path)?;
    let meta = match fs::symlink_metadata(&resolved_path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => {
            return Err(HostIoError::Io {
                path: resolved_path,
                message: err.to_string(),
            });
        }
    };

    let (mut store, _) = load_displaced_hooks_from_resolved(&resolved_path)?;
    store.clear_slot(slot);

    let encoded = serialize_store(&store)?;
    atomic_write_preserving_permissions(&resolved_path, &encoded, Some(meta.permissions()))
}

fn load_displaced_hooks_from_resolved(
    resolved_path: &Path,
) -> Result<(DisplacedHooksStore, Option<fs::Permissions>), HostIoError> {
    let permissions = match fs::symlink_metadata(resolved_path) {
        Ok(meta) => Some(meta.permissions()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return Ok((DisplacedHooksStore::default(), None));
        }
        Err(err) => {
            return Err(HostIoError::Io {
                path: resolved_path.to_path_buf(),
                message: err.to_string(),
            });
        }
    };

    let bytes = fs::read(resolved_path).map_err(|err| HostIoError::Io {
        path: resolved_path.to_path_buf(),
        message: err.to_string(),
    })?;

    let map = parse_json_object_bytes(resolved_path, &bytes)?;
    let store: DisplacedHooksStore =
        serde_json::from_value(Value::Object(map)).map_err(|err| HostIoError::ParseError {
            path: resolved_path.to_path_buf(),
            message: err.to_string(),
        })?;

    Ok((store, permissions))
}

fn serialize_store(store: &DisplacedHooksStore) -> Result<Vec<u8>, HostIoError> {
    let mut encoded =
        serde_json::to_vec_pretty(store).map_err(|err| HostIoError::Serialize(err.to_string()))?;
    encoded.push(b'\n');
    Ok(encoded)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use serde_json::json;

    use super::*;

    static SIDECAR_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let seq = SIDECAR_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy_statusline_host_sidecar_test_{name}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn missing_sidecar_reads_as_empty_without_touching_disk() {
        let dir = temp_dir("missing");
        let sidecar = dir.join("nested/host-displaced-hooks.json");

        let loaded = load_displaced_hooks(&sidecar).expect("missing sidecar should load empty");
        assert_eq!(loaded, DisplacedHooksStore::default());
        assert_eq!(loaded.schema_version, 1);
        assert_eq!(loaded.slot(SidecarHookSlot::StatusLine), None);
        assert_eq!(loaded.slot(SidecarHookSlot::Title), None);
        assert!(!sidecar.exists());
        assert!(!dir.join("nested").exists());

        clear_displaced_hook(&sidecar, SidecarHookSlot::StatusLine)
            .expect("clearing missing sidecar is a no-op");
        assert!(!sidecar.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_read_and_clear_slots_independently_with_exact_raw_json_and_camel_case_keys() {
        let dir = temp_dir("roundtrip");
        let sidecar = dir.join("config/host-displaced-hooks.json");

        let status_block = json!({
            "type": "command",
            "command": "node ~/my-statusline.js",
            "enabled": true,
            "padding": 2,
            "customMeta": { "owner": "user", "tags": ["a", "b"] }
        });
        let title_block = json!({
            "type": "command",
            "command": "printf 'title'",
            "enabled": false,
            "extraFlag": 99
        });

        save_displaced_hook(
            &sidecar,
            SidecarHookSlot::StatusLine,
            DisplacedHookSnapshot {
                displaced_at_unix: 1_700_000_010,
                original_block: status_block.clone(),
            },
        )
        .expect("save statusLine slot");

        save_displaced_hook(
            &sidecar,
            SidecarHookSlot::Title,
            DisplacedHookSnapshot {
                displaced_at_unix: 1_700_000_020,
                original_block: title_block.clone(),
            },
        )
        .expect("save title slot");

        let raw_json: Value = serde_json::from_slice(&fs::read(&sidecar).expect("read sidecar"))
            .expect("parse sidecar json");
        assert_eq!(raw_json.get("schemaVersion"), Some(&json!(1)));
        assert_eq!(
            raw_json
                .get("statusLine")
                .and_then(|v| v.get("displacedAtUnix")),
            Some(&json!(1_700_000_010_u64))
        );
        assert_eq!(
            raw_json
                .get("statusLine")
                .and_then(|v| v.get("originalBlock")),
            Some(&status_block)
        );
        assert_eq!(
            raw_json.get("title").and_then(|v| v.get("displacedAtUnix")),
            Some(&json!(1_700_000_020_u64))
        );
        assert_eq!(
            raw_json.get("title").and_then(|v| v.get("originalBlock")),
            Some(&title_block)
        );

        clear_displaced_hook(&sidecar, SidecarHookSlot::StatusLine).expect("clear statusLine slot");

        let reloaded = load_displaced_hooks(&sidecar).expect("reload sidecar");
        assert_eq!(reloaded.slot(SidecarHookSlot::StatusLine), None);
        assert_eq!(
            reloaded.slot(SidecarHookSlot::Title),
            Some(&DisplacedHookSnapshot {
                displaced_at_unix: 1_700_000_020,
                original_block: title_block,
            })
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_sidecar_aborts_without_mutating_disk() {
        let dir = temp_dir("malformed");
        let sidecar = dir.join("host-displaced-hooks.json");
        let bad_bytes = b"{ broken json";
        fs::write(&sidecar, bad_bytes).expect("write malformed sidecar");

        let load_err = load_displaced_hooks(&sidecar).expect_err("malformed sidecar must error");
        assert!(matches!(load_err, HostIoError::ParseError { .. }));

        let save_err = save_displaced_hook(
            &sidecar,
            SidecarHookSlot::Title,
            DisplacedHookSnapshot {
                displaced_at_unix: 123,
                original_block: json!({ "command": "x" }),
            },
        )
        .expect_err("save over malformed sidecar must error");
        assert!(matches!(save_err, HostIoError::ParseError { .. }));
        assert_eq!(fs::read(&sidecar).unwrap(), bad_bytes);

        let _ = fs::remove_dir_all(&dir);
    }
}
