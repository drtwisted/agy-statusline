//! Atomic Antigravity CLI `settings.json` integration bridge for `statusLine` and `title` (Wave 4).

pub mod command;
pub mod doctor;
pub mod hooks;
pub mod io;
pub mod paths;
pub mod sidecar;

pub use command::{
    CommandEnv, CommandFormatError, CommandFormatOptions, CommandStrategy, format_hook_command,
    is_agy_statusline_command, parse_leading_executable_token,
};
pub use doctor::{DiagnosticSeverity, HostDiagnostic, HostReport, diagnose_host, diagnostic_codes};
pub use hooks::{
    HookError, HookInspection, HookKind, HookMutationOutcome, HookState, HostHooksInspection,
    InstallHookRequest, InstalledHook, StatusLineOptions, StatusLinePatch, TitleOptions,
    UninstallHookRequest, classify_hook_value, configure_status_line, inspect_hooks, install_hook,
    toggle_hook, uninstall_hook,
};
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
