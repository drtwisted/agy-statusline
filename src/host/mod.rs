//! Atomic Antigravity CLI `settings.json` integration bridge for `statusLine` and `title` (Wave 4).

pub mod io;
pub mod paths;
pub mod sidecar;

pub use io::{
    HostIoError, HostSettingsDocument, HostWriteOutcome, MAX_HOST_BACKUPS, MAX_SYMLINK_DEPTH,
    load_settings_document, resolve_symlink_target, write_settings_document,
};
pub use paths::{
    HostPathError, displaced_hooks_sidecar_path, resolve_host_settings_path,
    resolve_host_settings_path_with_env,
};
pub use sidecar::{
    DisplacedHookSnapshot, DisplacedHooksStore, SIDECAR_SCHEMA_VERSION, SidecarHookSlot,
    clear_displaced_hook, load_displaced_hooks, save_displaced_hook,
};
