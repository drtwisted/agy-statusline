//! Independent lifecycle operations (`inspect`, `install`, `configure`, `toggle`, `uninstall`)
//! for Antigravity CLI's `statusLine` and `title` hooks.

use std::fmt;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::command::is_agy_statusline_command;
use super::io::{
    HostIoError, HostWriteOutcome, load_settings_document, unix_timestamp_secs,
    write_settings_document,
};
use super::sidecar::{
    DisplacedHookSnapshot, SidecarHookSlot, clear_displaced_hook, load_displaced_hooks,
    save_displaced_hook,
};

const HOOK_TYPE_COMMAND: &str = "command";

/// Identifies one of Antigravity CLI's two independent hook blocks in `settings.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HookKind {
    /// The `statusLine` hook block.
    StatusLine,
    /// The `title` hook block.
    Title,
}

impl HookKind {
    /// Returns the top-level JSON object key in Antigravity CLI's `settings.json`.
    #[must_use]
    pub const fn settings_key(self) -> &'static str {
        match self {
            Self::StatusLine => "statusLine",
            Self::Title => "title",
        }
    }

    /// Returns the corresponding sidecar storage slot in `host-displaced-hooks.json`.
    #[must_use]
    pub const fn sidecar_slot(self) -> SidecarHookSlot {
        match self {
            Self::StatusLine => SidecarHookSlot::StatusLine,
            Self::Title => SidecarHookSlot::Title,
        }
    }
}

impl fmt::Display for HookKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.settings_key())
    }
}

/// Configuration fields for Antigravity CLI's `statusLine` hook block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusLineOptions {
    /// Whether the `statusLine` hook is enabled (`true` by default).
    pub enabled: bool,
    /// Vertical padding applied around the status line (`0` by default).
    pub padding: u32,
    /// Whether to stack `agy-statusline` with Antigravity CLI's default status line (`false` by default).
    pub stack_with_default: bool,
}

impl Default for StatusLineOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            padding: 0,
            stack_with_default: false,
        }
    }
}

/// Configuration fields for Antigravity CLI's `title` hook block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitleOptions {
    /// Whether the `title` hook is enabled (`true` by default).
    pub enabled: bool,
}

impl Default for TitleOptions {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// Partial update patch applied to an already-installed `statusLine` hook via [`configure_status_line`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StatusLinePatch {
    /// Optional replacement for `enabled`.
    pub enabled: Option<bool>,
    /// Optional replacement for `padding`.
    pub padding: Option<u32>,
    /// Optional replacement for `stack_with_default`.
    pub stack_with_default: Option<bool>,
}

/// Parsed fields of an `agy-statusline`-owned hook block in `settings.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct InstalledHook {
    /// Configured shell command string.
    pub command: String,
    /// Effective enabled state (`true` when `enabled` is omitted or `true`).
    pub enabled: bool,
    /// Configured `padding` for `statusLine` (`None` for `title`).
    pub padding: Option<u32>,
    /// Configured `stack_with_default` for `statusLine` (`None` for `title`).
    pub stack_with_default: Option<bool>,
    /// Raw JSON value read from `settings.json`.
    pub raw: Value,
}

/// Classification of a single hook entry in Antigravity CLI's `settings.json`.
#[derive(Debug, Clone, PartialEq)]
pub enum HookState {
    /// Hook key is absent or `null`.
    NotInstalled,
    /// Hook is an `agy-statusline`-owned structured command object and enabled.
    Installed(InstalledHook),
    /// Hook is an `agy-statusline`-owned structured command object with `enabled: false`.
    InstalledDisabled(InstalledHook),
    /// Hook is a valid `type: "command"` object owned by an external command.
    ExternalCommand {
        /// Configured external command string.
        command: String,
        /// Effective enabled state.
        enabled: bool,
        /// Raw JSON value preserved from `settings.json`.
        raw: Value,
    },
    /// Hook has an invalid or unsupported JSON shape (e.g., boolean, string, missing/wrong `type`,
    /// missing/empty `command`, or invalid field type).
    InvalidShape {
        /// Human-readable reason explaining why the shape is invalid.
        reason: String,
        /// Whether the malformed value is an object containing a non-empty string `command`.
        has_command: bool,
        /// Raw JSON value preserved from `settings.json`.
        raw: Value,
    },
}

/// Inspection summary for a single hook (`statusLine` or `title`).
#[derive(Debug, Clone, PartialEq)]
pub struct HookInspection {
    /// Hook slot inspected.
    pub hook: HookKind,
    /// Classified state of the hook inside `settings.json`.
    pub state: HookState,
    /// Whether a displaced-hook snapshot exists for this hook in `host-displaced-hooks.json`.
    pub has_displaced_snapshot: bool,
}

/// Combined read-only inspection of Antigravity CLI's `settings.json` and sidecar store.
#[derive(Debug, Clone, PartialEq)]
pub struct HostHooksInspection {
    /// Caller-supplied `settings.json` path.
    pub settings_path: PathBuf,
    /// Resolved target path after following any symlinks.
    pub resolved_settings_path: PathBuf,
    /// Whether the resolved `settings.json` file currently exists on disk.
    pub settings_exists: bool,
    /// Inspection result for `statusLine`.
    pub status_line: HookInspection,
    /// Inspection result for `title`.
    pub title: HookInspection,
}

/// Request parameters for [`install_hook`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallHookRequest {
    /// Target hook (`StatusLine` or `Title`).
    pub hook: HookKind,
    /// Formatted command string written to `"command"`.
    pub command: String,
    /// Optional `statusLine` options. When `None` and updating an already-installed `statusLine`,
    /// existing `enabled`, `padding`, and `stack_with_default` values are preserved.
    pub status_line_options: Option<StatusLineOptions>,
    /// Optional `title` options. When `None` and updating an already-installed `title`,
    /// existing `enabled` is preserved.
    pub title_options: Option<TitleOptions>,
    /// Whether displacing an `ExternalCommand` or command-bearing malformed object is permitted.
    pub force: bool,
}

impl InstallHookRequest {
    /// Creates an installation request for `statusLine`.
    #[must_use]
    pub fn status_line(
        command: impl Into<String>,
        options: Option<StatusLineOptions>,
        force: bool,
    ) -> Self {
        Self {
            hook: HookKind::StatusLine,
            command: command.into(),
            status_line_options: options,
            title_options: None,
            force,
        }
    }

    /// Creates an installation request for `title`.
    #[must_use]
    pub fn title(command: impl Into<String>, options: Option<TitleOptions>, force: bool) -> Self {
        Self {
            hook: HookKind::Title,
            command: command.into(),
            status_line_options: None,
            title_options: options,
            force,
        }
    }
}

/// Request parameters for [`uninstall_hook`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UninstallHookRequest {
    /// Target hook (`StatusLine` or `Title`).
    pub hook: HookKind,
    /// Whether removing an `ExternalCommand` or command-bearing malformed object is permitted.
    pub force: bool,
    /// When `true`, restore the displaced hook snapshot from the sidecar and clear its slot.
    pub restore_previous: bool,
}

impl UninstallHookRequest {
    /// Creates a default clean-uninstall request (`force: false`, `restore_previous: false`).
    #[must_use]
    pub const fn new(hook: HookKind) -> Self {
        Self {
            hook,
            force: false,
            restore_previous: false,
        }
    }
}

/// Result metadata returned by lifecycle mutation functions.
#[derive(Debug, Clone, PartialEq)]
pub struct HookMutationOutcome {
    /// Hook slot operated on.
    pub hook: HookKind,
    /// Whether `settings.json` was modified on disk.
    pub changed: bool,
    /// Hook classification prior to the mutation.
    pub state_before: HookState,
    /// Hook classification after the mutation.
    pub state_after: HookState,
    /// Whether an external or command-bearing block was snapshotted into the sidecar store.
    pub displaced_snapshot_saved: bool,
    /// Whether the hook was restored from a sidecar displaced-hook snapshot.
    pub restored_from_sidecar: bool,
    /// Atomic write & backup metadata when `settings.json` was written (`None` on no-ops).
    pub write_outcome: Option<HostWriteOutcome>,
}

/// Error returned by host hook inspection or lifecycle operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookError {
    /// Caller supplied an empty or whitespace-only command string.
    EmptyCommand,
    /// Hook is not installed (cannot configure or toggle a non-existent owned hook).
    HookNotInstalled {
        /// Target hook slot.
        hook: HookKind,
    },
    /// Operation refused to overwrite or remove an external or command-bearing hook without `force`.
    ExternalCommandConflict {
        /// Target hook slot.
        hook: HookKind,
        /// Explanation of the conflicting entry.
        reason: String,
    },
    /// Operation could not mutate an owned hook because its shape is invalid.
    InvalidHookShape {
        /// Target hook slot.
        hook: HookKind,
        /// Explanation of the invalid shape.
        reason: String,
    },
    /// `restore_previous: true` was requested, but no displaced snapshot exists in the sidecar.
    NoDisplacedHookToRestore {
        /// Target hook slot.
        hook: HookKind,
    },
    /// Underlying host JSON/symlink/sidecar I/O error.
    Io(HostIoError),
}

impl fmt::Display for HookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCommand => f.write_str("hook command must not be empty or whitespace-only"),
            Self::HookNotInstalled { hook } => {
                write!(f, "{hook} hook is not installed in settings.json")
            }
            Self::ExternalCommandConflict { hook, reason } => {
                write!(
                    f,
                    "refusing to modify external {hook} hook without force: {reason}"
                )
            }
            Self::InvalidHookShape { hook, reason } => {
                write!(f, "{hook} hook has an invalid shape: {reason}")
            }
            Self::NoDisplacedHookToRestore { hook } => {
                write!(f, "no displaced {hook} hook snapshot found to restore")
            }
            Self::Io(err) => fmt::Display::fmt(err, f),
        }
    }
}

impl std::error::Error for HookError {}

impl From<HostIoError> for HookError {
    fn from(value: HostIoError) -> Self {
        Self::Io(value)
    }
}

/// Classifies a single hook JSON value into [`HookState`].
#[must_use]
pub fn classify_hook_value(hook: HookKind, value: Option<&Value>) -> HookState {
    let Some(raw) = value else {
        return HookState::NotInstalled;
    };
    if raw.is_null() {
        return HookState::NotInstalled;
    }

    let Some(map) = raw.as_object() else {
        return HookState::InvalidShape {
            reason: format!(
                "expected JSON object for {hook}, found {}",
                json_type_name(raw)
            ),
            has_command: false,
            raw: raw.clone(),
        };
    };

    let non_empty_command = match map.get("command") {
        Some(Value::String(cmd)) if !cmd.trim().is_empty() => Some(cmd.as_str()),
        _ => None,
    };
    let has_command = non_empty_command.is_some();

    match map.get("type") {
        Some(Value::String(ty)) if ty == HOOK_TYPE_COMMAND => {}
        Some(Value::String(other)) => {
            return HookState::InvalidShape {
                reason: format!("expected type \"command\", found \"{other}\""),
                has_command,
                raw: raw.clone(),
            };
        }
        Some(other) => {
            return HookState::InvalidShape {
                reason: format!(
                    "expected string type \"command\", found {}",
                    json_type_name(other)
                ),
                has_command,
                raw: raw.clone(),
            };
        }
        None => {
            return HookState::InvalidShape {
                reason: String::from("missing required \"type\": \"command\" field"),
                has_command,
                raw: raw.clone(),
            };
        }
    }

    let Some(command) = non_empty_command else {
        let reason = match map.get("command") {
            None => String::from("missing required \"command\" string field"),
            Some(Value::String(_)) => String::from("\"command\" string must not be empty"),
            Some(other) => format!(
                "expected string \"command\" field, found {}",
                json_type_name(other)
            ),
        };
        return HookState::InvalidShape {
            reason,
            has_command: false,
            raw: raw.clone(),
        };
    };

    let enabled = match map.get("enabled") {
        None => true,
        Some(Value::Bool(b)) => *b,
        Some(other) => {
            return HookState::InvalidShape {
                reason: format!(
                    "expected boolean \"enabled\" field, found {}",
                    json_type_name(other)
                ),
                has_command: true,
                raw: raw.clone(),
            };
        }
    };

    if !is_agy_statusline_command(command) {
        return HookState::ExternalCommand {
            command: command.to_owned(),
            enabled,
            raw: raw.clone(),
        };
    }

    let (padding, stack_with_default) = if hook == HookKind::StatusLine {
        let padding = match map.get("padding") {
            None => 0,
            Some(Value::Number(num)) => match num.as_u64().and_then(|v| u32::try_from(v).ok()) {
                Some(p) => p,
                None => {
                    return HookState::InvalidShape {
                        reason: String::from(
                            "expected non-negative integer \"padding\" within u32 range",
                        ),
                        has_command: true,
                        raw: raw.clone(),
                    };
                }
            },
            Some(other) => {
                return HookState::InvalidShape {
                    reason: format!(
                        "expected integer \"padding\" field, found {}",
                        json_type_name(other)
                    ),
                    has_command: true,
                    raw: raw.clone(),
                };
            }
        };

        let stack_with_default = match map.get("stack_with_default") {
            None => false,
            Some(Value::Bool(b)) => *b,
            Some(other) => {
                return HookState::InvalidShape {
                    reason: format!(
                        "expected boolean \"stack_with_default\" field, found {}",
                        json_type_name(other)
                    ),
                    has_command: true,
                    raw: raw.clone(),
                };
            }
        };

        (Some(padding), Some(stack_with_default))
    } else {
        (None, None)
    };

    let installed = InstalledHook {
        command: command.to_owned(),
        enabled,
        padding,
        stack_with_default,
        raw: raw.clone(),
    };

    if enabled {
        HookState::Installed(installed)
    } else {
        HookState::InstalledDisabled(installed)
    }
}

/// Performs read-only inspection of both `statusLine` and `title` hooks plus displaced-hook
/// snapshot availability without creating or modifying files on disk.
///
/// # Errors
///
/// Returns [`HookError::Io`] if symlink resolution fails or an existing `settings.json` or
/// sidecar file contains malformed JSON or a non-object root.
pub fn inspect_hooks(
    settings_path: &Path,
    sidecar_path: &Path,
) -> Result<HostHooksInspection, HookError> {
    let doc = load_settings_document(settings_path)?;
    let store = load_displaced_hooks(sidecar_path)?;

    let status_state = classify_hook_value(HookKind::StatusLine, doc.root.get("statusLine"));
    let title_state = classify_hook_value(HookKind::Title, doc.root.get("title"));

    Ok(HostHooksInspection {
        settings_path: doc.path,
        resolved_settings_path: doc.resolved_path,
        settings_exists: doc.exists,
        status_line: HookInspection {
            hook: HookKind::StatusLine,
            state: status_state,
            has_displaced_snapshot: store.slot(SidecarHookSlot::StatusLine).is_some(),
        },
        title: HookInspection {
            hook: HookKind::Title,
            state: title_state,
            has_displaced_snapshot: store.slot(SidecarHookSlot::Title).is_some(),
        },
    })
}

/// Installs or updates an `agy-statusline` hook block as a structured command object.
///
/// - Preserves unrelated keys in `settings.json` and never writes boolean hook values or foreign
///   metadata keys.
/// - Auto-repairs command-less invalid shapes (such as `"statusLine": true/false`) after backup
///   without requiring `force: true`.
/// - Refuses to overwrite an `ExternalCommand` or command-bearing invalid object unless
///   `request.force` is `true`, in which case it snapshots the displaced raw JSON block into
///   `sidecar_path` before mutating `settings.json`.
/// - When updating an already-installed owned hook with `None` options, preserves existing
///   `enabled`, `padding`, and `stack_with_default` settings.
///
/// # Errors
///
/// Returns [`HookError`] if the command is blank, a conflict requires `force: true`, sidecar
/// snapshotting fails, or reading/writing `settings.json` fails.
pub fn install_hook(
    settings_path: &Path,
    sidecar_path: &Path,
    request: InstallHookRequest,
) -> Result<HookMutationOutcome, HookError> {
    let command = request.command.trim();
    if command.is_empty() {
        return Err(HookError::EmptyCommand);
    }

    let mut doc = load_settings_document(settings_path)?;
    let key = request.hook.settings_key();
    let existing_value = doc.root.get(key).cloned();
    let state_before = classify_hook_value(request.hook, existing_value.as_ref());

    let mut displaced_snapshot_saved = false;
    match &state_before {
        HookState::NotInstalled | HookState::Installed(_) | HookState::InstalledDisabled(_) => {}
        HookState::InvalidShape {
            has_command: false, ..
        } => {}
        HookState::ExternalCommand {
            command: ext, raw, ..
        } => {
            if !request.force {
                return Err(HookError::ExternalCommandConflict {
                    hook: request.hook,
                    reason: format!("existing external command \"{ext}\""),
                });
            }
            save_displaced_hook(
                sidecar_path,
                request.hook.sidecar_slot(),
                DisplacedHookSnapshot {
                    displaced_at_unix: unix_timestamp_secs(),
                    original_block: raw.clone(),
                },
            )?;
            displaced_snapshot_saved = true;
        }
        HookState::InvalidShape {
            has_command: true,
            reason,
            raw,
        } => {
            if !request.force {
                return Err(HookError::ExternalCommandConflict {
                    hook: request.hook,
                    reason: format!("command-bearing malformed object ({reason})"),
                });
            }
            save_displaced_hook(
                sidecar_path,
                request.hook.sidecar_slot(),
                DisplacedHookSnapshot {
                    displaced_at_unix: unix_timestamp_secs(),
                    original_block: raw.clone(),
                },
            )?;
            displaced_snapshot_saved = true;
        }
    }

    let new_value = match request.hook {
        HookKind::StatusLine => {
            let opts = match request.status_line_options {
                Some(opts) => opts,
                None => match &state_before {
                    HookState::Installed(h) | HookState::InstalledDisabled(h) => {
                        StatusLineOptions {
                            enabled: h.enabled,
                            padding: h.padding.unwrap_or(0),
                            stack_with_default: h.stack_with_default.unwrap_or(false),
                        }
                    }
                    _ => StatusLineOptions::default(),
                },
            };
            build_status_line_value(command, opts)
        }
        HookKind::Title => {
            let opts = match request.title_options {
                Some(opts) => opts,
                None => match &state_before {
                    HookState::Installed(h) | HookState::InstalledDisabled(h) => {
                        TitleOptions { enabled: h.enabled }
                    }
                    _ => TitleOptions::default(),
                },
            };
            build_title_value(command, opts)
        }
    };

    let state_after = classify_hook_value(request.hook, Some(&new_value));
    if doc.exists && existing_value.as_ref() == Some(&new_value) {
        return Ok(HookMutationOutcome {
            hook: request.hook,
            changed: false,
            state_before,
            state_after,
            displaced_snapshot_saved,
            restored_from_sidecar: false,
            write_outcome: None,
        });
    }

    doc.root.insert(key.to_owned(), new_value);
    let write_outcome = write_settings_document(settings_path, &doc.root)?;

    Ok(HookMutationOutcome {
        hook: request.hook,
        changed: true,
        state_before,
        state_after,
        displaced_snapshot_saved,
        restored_from_sidecar: false,
        write_outcome: Some(write_outcome),
    })
}

/// Updates `enabled`, `padding`, and/or `stack_with_default` on an already-installed owned
/// `statusLine` hook without altering its `command` or unrelated settings.
///
/// # Errors
///
/// Returns [`HookError`] if `statusLine` is not installed, is owned by an external command, has
/// an invalid shape, or `settings.json` I/O fails.
pub fn configure_status_line(
    settings_path: &Path,
    patch: StatusLinePatch,
) -> Result<HookMutationOutcome, HookError> {
    let mut doc = load_settings_document(settings_path)?;
    let key = HookKind::StatusLine.settings_key();
    let existing_value = doc.root.get(key).cloned();
    let state_before = classify_hook_value(HookKind::StatusLine, existing_value.as_ref());

    let installed = require_owned_hook(HookKind::StatusLine, &state_before)?;
    let opts = StatusLineOptions {
        enabled: patch.enabled.unwrap_or(installed.enabled),
        padding: patch
            .padding
            .unwrap_or_else(|| installed.padding.unwrap_or(0)),
        stack_with_default: patch
            .stack_with_default
            .unwrap_or_else(|| installed.stack_with_default.unwrap_or(false)),
    };

    let new_value = build_status_line_value(&installed.command, opts);
    let state_after = classify_hook_value(HookKind::StatusLine, Some(&new_value));
    if doc.exists && existing_value.as_ref() == Some(&new_value) {
        return Ok(HookMutationOutcome {
            hook: HookKind::StatusLine,
            changed: false,
            state_before,
            state_after,
            displaced_snapshot_saved: false,
            restored_from_sidecar: false,
            write_outcome: None,
        });
    }

    doc.root.insert(key.to_owned(), new_value);
    let write_outcome = write_settings_document(settings_path, &doc.root)?;

    Ok(HookMutationOutcome {
        hook: HookKind::StatusLine,
        changed: true,
        state_before,
        state_after,
        displaced_snapshot_saved: false,
        restored_from_sidecar: false,
        write_outcome: Some(write_outcome),
    })
}

/// Toggles the `enabled` field of an installed `agy-statusline` hook (`statusLine` or `title`)
/// while preserving `command`, `padding`, and `stack_with_default`.
///
/// Always writes a structured command object and never writes boolean hook values.
///
/// # Errors
///
/// Returns [`HookError`] if the hook is not installed, is owned by an external command, has an
/// invalid shape, or `settings.json` I/O fails.
pub fn toggle_hook(
    settings_path: &Path,
    hook: HookKind,
    enabled: bool,
) -> Result<HookMutationOutcome, HookError> {
    let mut doc = load_settings_document(settings_path)?;
    let key = hook.settings_key();
    let existing_value = doc.root.get(key).cloned();
    let state_before = classify_hook_value(hook, existing_value.as_ref());

    let installed = require_owned_hook(hook, &state_before)?;
    let new_value = match hook {
        HookKind::StatusLine => build_status_line_value(
            &installed.command,
            StatusLineOptions {
                enabled,
                padding: installed.padding.unwrap_or(0),
                stack_with_default: installed.stack_with_default.unwrap_or(false),
            },
        ),
        HookKind::Title => build_title_value(&installed.command, TitleOptions { enabled }),
    };

    let state_after = classify_hook_value(hook, Some(&new_value));
    if doc.exists && existing_value.as_ref() == Some(&new_value) {
        return Ok(HookMutationOutcome {
            hook,
            changed: false,
            state_before,
            state_after,
            displaced_snapshot_saved: false,
            restored_from_sidecar: false,
            write_outcome: None,
        });
    }

    doc.root.insert(key.to_owned(), new_value);
    let write_outcome = write_settings_document(settings_path, &doc.root)?;

    Ok(HookMutationOutcome {
        hook,
        changed: true,
        state_before,
        state_after,
        displaced_snapshot_saved: false,
        restored_from_sidecar: false,
        write_outcome: Some(write_outcome),
    })
}

/// Uninstalls a hook from `settings.json`, or restores a previously displaced hook snapshot from
/// `sidecar_path` when `request.restore_previous` is `true`.
///
/// - Refuses removing or replacing an `ExternalCommand` or command-bearing invalid object unless
///   `request.force` is `true`.
/// - When `request.restore_previous` is `false`, cleanly removes the hook key (or returns a no-op
///   when already absent) without requiring `sidecar_path` to exist.
/// - When `request.restore_previous` is `true`, verifies a displaced snapshot exists in
///   `sidecar_path` (returning [`HookError::NoDisplacedHookToRestore`] without modifying
///   `settings.json` if missing), writes the exact displaced raw JSON block back into
///   `settings.json`, and clears that hook's sidecar slot.
///
/// # Errors
///
/// Returns [`HookError`] on conflict without `force`, missing snapshot on `restore_previous`,
/// or `settings.json`/sidecar I/O failures.
pub fn uninstall_hook(
    settings_path: &Path,
    sidecar_path: &Path,
    request: UninstallHookRequest,
) -> Result<HookMutationOutcome, HookError> {
    let mut doc = load_settings_document(settings_path)?;
    let key = request.hook.settings_key();
    let existing_value = doc.root.get(key).cloned();
    let state_before = classify_hook_value(request.hook, existing_value.as_ref());

    match &state_before {
        HookState::ExternalCommand { command, .. } if !request.force => {
            return Err(HookError::ExternalCommandConflict {
                hook: request.hook,
                reason: format!("existing external command \"{command}\""),
            });
        }
        HookState::InvalidShape {
            has_command: true,
            reason,
            ..
        } if !request.force => {
            return Err(HookError::ExternalCommandConflict {
                hook: request.hook,
                reason: format!("command-bearing malformed object ({reason})"),
            });
        }
        _ => {}
    }

    if request.restore_previous {
        let store = load_displaced_hooks(sidecar_path)?;
        let Some(snapshot) = store.slot(request.hook.sidecar_slot()).cloned() else {
            return Err(HookError::NoDisplacedHookToRestore { hook: request.hook });
        };

        let restored_block = snapshot.original_block;
        let state_after = classify_hook_value(request.hook, Some(&restored_block));
        doc.root.insert(key.to_owned(), restored_block);
        let write_outcome = write_settings_document(settings_path, &doc.root)?;
        clear_displaced_hook(sidecar_path, request.hook.sidecar_slot())?;

        return Ok(HookMutationOutcome {
            hook: request.hook,
            changed: true,
            state_before,
            state_after,
            displaced_snapshot_saved: false,
            restored_from_sidecar: true,
            write_outcome: Some(write_outcome),
        });
    }

    if existing_value.is_none() {
        return Ok(HookMutationOutcome {
            hook: request.hook,
            changed: false,
            state_before,
            state_after: HookState::NotInstalled,
            displaced_snapshot_saved: false,
            restored_from_sidecar: false,
            write_outcome: None,
        });
    }

    doc.root.remove(key);
    let write_outcome = write_settings_document(settings_path, &doc.root)?;

    Ok(HookMutationOutcome {
        hook: request.hook,
        changed: true,
        state_before,
        state_after: HookState::NotInstalled,
        displaced_snapshot_saved: false,
        restored_from_sidecar: false,
        write_outcome: Some(write_outcome),
    })
}

fn require_owned_hook(hook: HookKind, state: &HookState) -> Result<&InstalledHook, HookError> {
    match state {
        HookState::Installed(installed) | HookState::InstalledDisabled(installed) => Ok(installed),
        HookState::NotInstalled => Err(HookError::HookNotInstalled { hook }),
        HookState::ExternalCommand { command, .. } => Err(HookError::ExternalCommandConflict {
            hook,
            reason: format!("existing external command \"{command}\""),
        }),
        HookState::InvalidShape { reason, .. } => Err(HookError::InvalidHookShape {
            hook,
            reason: reason.clone(),
        }),
    }
}

fn build_status_line_value(command: &str, opts: StatusLineOptions) -> Value {
    let mut map = Map::new();
    map.insert(String::from("type"), json!(HOOK_TYPE_COMMAND));
    map.insert(String::from("command"), json!(command));
    map.insert(String::from("enabled"), json!(opts.enabled));
    map.insert(String::from("padding"), json!(opts.padding));
    map.insert(
        String::from("stack_with_default"),
        json!(opts.stack_with_default),
    );
    Value::Object(map)
}

fn build_title_value(command: &str, opts: TitleOptions) -> Value {
    let mut map = Map::new();
    map.insert(String::from("type"), json!(HOOK_TYPE_COMMAND));
    map.insert(String::from("command"), json!(command));
    map.insert(String::from("enabled"), json!(opts.enabled));
    Value::Object(map)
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    use serde_json::json;

    use super::*;

    static HOOKS_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let seq = HOOKS_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy_statusline_host_hooks_test_{name}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    fn read_json(path: &Path) -> Value {
        serde_json::from_slice(&fs::read(path).expect("read json file")).expect("parse json file")
    }

    #[test]
    fn inspect_missing_files_returns_not_installed_without_touching_disk() {
        let dir = temp_dir("inspect_missing");
        let settings = dir.join("agy/settings.json");
        let sidecar = dir.join("cfg/host-displaced-hooks.json");

        let report = inspect_hooks(&settings, &sidecar).expect("inspect missing files");
        assert!(!report.settings_exists);
        assert_eq!(report.status_line.state, HookState::NotInstalled);
        assert!(!report.status_line.has_displaced_snapshot);
        assert_eq!(report.title.state, HookState::NotInstalled);
        assert!(!report.title.has_displaced_snapshot);
        assert!(!settings.exists());
        assert!(!sidecar.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn independent_install_configure_and_toggle_preserve_options_and_unrelated_keys() {
        let dir = temp_dir("independent_lifecycle");
        let settings = dir.join("settings.json");
        let sidecar = dir.join("host-displaced-hooks.json");

        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "theme": "tokyo-night",
                "telemetry": false,
                "editor": { "tabSize": 2 }
            }))
            .expect("serialize seed settings"),
        )
        .expect("write seed settings");

        let sl_install = install_hook(
            &settings,
            &sidecar,
            InstallHookRequest::status_line(
                "agy-statusline",
                Some(StatusLineOptions {
                    enabled: true,
                    padding: 1,
                    stack_with_default: true,
                }),
                false,
            ),
        )
        .expect("install statusLine");
        assert!(sl_install.changed);

        let title_install = install_hook(
            &settings,
            &sidecar,
            InstallHookRequest::title("agy-statusline --title", None, false),
        )
        .expect("install title");
        assert!(title_install.changed);

        // Toggle title off: statusLine must remain enabled with padding=1, stack_with_default=true.
        let toggle_title =
            toggle_hook(&settings, HookKind::Title, false).expect("toggle title off");
        assert!(toggle_title.changed);
        assert!(matches!(
            toggle_title.state_after,
            HookState::InstalledDisabled(_)
        ));

        let mid = inspect_hooks(&settings, &sidecar).expect("inspect mid-state");
        assert!(matches!(mid.status_line.state, HookState::Installed(_)));
        assert!(matches!(mid.title.state, HookState::InstalledDisabled(_)));

        // Configure statusLine padding=2 and toggle statusLine off & back on.
        configure_status_line(
            &settings,
            StatusLinePatch {
                enabled: None,
                padding: Some(2),
                stack_with_default: None,
            },
        )
        .expect("configure padding=2");

        toggle_hook(&settings, HookKind::StatusLine, false).expect("disable statusLine");
        toggle_hook(&settings, HookKind::StatusLine, true).expect("re-enable statusLine");

        // Updating command via install with options: None preserves padding=2 and stack_with_default=true.
        install_hook(
            &settings,
            &sidecar,
            InstallHookRequest::status_line("/opt/bin/agy-statusline", None, false),
        )
        .expect("update statusLine command in place");

        let raw = read_json(&settings);
        assert_eq!(raw.get("theme"), Some(&json!("tokyo-night")));
        assert_eq!(raw.get("telemetry"), Some(&json!(false)));
        assert_eq!(raw.get("editor"), Some(&json!({ "tabSize": 2 })));
        assert_eq!(
            raw.get("statusLine"),
            Some(&json!({
                "type": "command",
                "command": "/opt/bin/agy-statusline",
                "enabled": true,
                "padding": 2,
                "stack_with_default": true
            }))
        );
        assert_eq!(
            raw.get("title"),
            Some(&json!({
                "type": "command",
                "command": "agy-statusline --title",
                "enabled": false
            }))
        );
        // Never write boolean values for hooks.
        assert!(!raw.get("statusLine").expect("statusLine").is_boolean());
        assert!(!raw.get("title").expect("title").is_boolean());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn boolean_and_commandless_invalid_shapes_auto_repair_without_force() {
        let dir = temp_dir("auto_repair");
        let settings = dir.join("settings.json");
        let sidecar = dir.join("host-displaced-hooks.json");

        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "statusLine": true,
                "title": { "enabled": false }
            }))
            .expect("serialize invalid shapes"),
        )
        .expect("write invalid shapes");

        let inspected = inspect_hooks(&settings, &sidecar).expect("inspect invalid shapes");
        assert!(matches!(
            inspected.status_line.state,
            HookState::InvalidShape {
                has_command: false,
                ..
            }
        ));
        assert!(matches!(
            inspected.title.state,
            HookState::InvalidShape {
                has_command: false,
                ..
            }
        ));

        let sl_repair = install_hook(
            &settings,
            &sidecar,
            InstallHookRequest::status_line("agy-statusline", None, false),
        )
        .expect("boolean statusLine should auto-repair without force");
        assert!(sl_repair.changed);
        assert!(!sl_repair.displaced_snapshot_saved);
        assert!(
            sl_repair
                .write_outcome
                .as_ref()
                .and_then(|o| o.backup_path.as_ref())
                .is_some(),
            "auto-repair must create a backup"
        );

        let title_repair = install_hook(
            &settings,
            &sidecar,
            InstallHookRequest::title("agy-statusline --title", None, false),
        )
        .expect("command-less title object should auto-repair without force");
        assert!(title_repair.changed);
        assert!(!title_repair.displaced_snapshot_saved);
        assert!(!sidecar.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn external_and_command_bearing_invalid_hooks_require_force() {
        let dir = temp_dir("conflict_guard");
        let settings = dir.join("settings.json");
        let sidecar = dir.join("host-displaced-hooks.json");

        let initial = json!({
            "statusLine": {
                "type": "command",
                "command": "node /home/me/agy-statusline-wrapper.js",
                "enabled": true,
                "customField": "keep"
            },
            "title": {
                "type": "legacy",
                "command": "echo my-title"
            }
        });
        let initial_bytes = serde_json::to_vec_pretty(&initial).expect("serialize initial");
        fs::write(&settings, &initial_bytes).expect("write initial");

        let sl_err = install_hook(
            &settings,
            &sidecar,
            InstallHookRequest::status_line("agy-statusline", None, false),
        )
        .expect_err("external statusLine must require force");
        assert!(matches!(
            sl_err,
            HookError::ExternalCommandConflict {
                hook: HookKind::StatusLine,
                ..
            }
        ));

        let title_err = install_hook(
            &settings,
            &sidecar,
            InstallHookRequest::title("agy-statusline --title", None, false),
        )
        .expect_err("command-bearing malformed title must require force");
        assert!(matches!(
            title_err,
            HookError::ExternalCommandConflict {
                hook: HookKind::Title,
                ..
            }
        ));

        let uninstall_err = uninstall_hook(
            &settings,
            &sidecar,
            UninstallHookRequest::new(HookKind::StatusLine),
        )
        .expect_err("uninstalling external statusLine must require force");
        assert!(matches!(
            uninstall_err,
            HookError::ExternalCommandConflict {
                hook: HookKind::StatusLine,
                ..
            }
        ));

        // Nothing on disk was modified.
        assert_eq!(fs::read(&settings).expect("read settings"), initial_bytes);
        assert!(!sidecar.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn forced_install_snapshots_displaced_hook_and_opt_in_restore_recovers_exact_block() {
        let dir = temp_dir("snapshot_and_restore");
        let settings = dir.join("settings.json");
        let sidecar = dir.join("config/host-displaced-hooks.json");

        let external_status_line = json!({
            "type": "command",
            "command": "python3 /Users/me/custom_status.py --json",
            "enabled": true,
            "padding": 3,
            "customMeta": { "preserve": [1, 2, 3] }
        });
        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "theme": "light",
                "statusLine": external_status_line.clone()
            }))
            .expect("serialize settings"),
        )
        .expect("write initial settings");

        let forced = install_hook(
            &settings,
            &sidecar,
            InstallHookRequest::status_line("agy-statusline", None, true),
        )
        .expect("forced install should succeed");
        assert!(forced.changed);
        assert!(forced.displaced_snapshot_saved);

        // settings.json must contain no foreign metadata keys while installed.
        let installed_json = read_json(&settings);
        let obj = installed_json.as_object().expect("root object");
        assert_eq!(obj.len(), 2);
        assert!(obj.contains_key("theme"));
        assert!(obj.contains_key("statusLine"));

        // Inspection reports the displaced snapshot is available.
        let inspected = inspect_hooks(&settings, &sidecar).expect("inspect after forced install");
        assert!(inspected.status_line.has_displaced_snapshot);
        assert!(!inspected.title.has_displaced_snapshot);

        // Re-installing with force over our own owned hook must NOT clobber the saved external snapshot.
        let second_force = install_hook(
            &settings,
            &sidecar,
            InstallHookRequest::status_line("/usr/local/bin/agy-statusline", None, true),
        )
        .expect("second forced install over owned hook");
        assert!(!second_force.displaced_snapshot_saved);

        // Opt-in restore puts back the exact raw JSON block and clears the sidecar slot.
        let restored = uninstall_hook(
            &settings,
            &sidecar,
            UninstallHookRequest {
                hook: HookKind::StatusLine,
                force: false,
                restore_previous: true,
            },
        )
        .expect("opt-in restore should succeed");
        assert!(restored.changed);
        assert!(restored.restored_from_sidecar);
        assert!(matches!(
            restored.state_after,
            HookState::ExternalCommand { .. }
        ));

        let after_restore = read_json(&settings);
        assert_eq!(after_restore.get("statusLine"), Some(&external_status_line));
        assert_eq!(after_restore.get("theme"), Some(&json!("light")));

        let after_inspect = inspect_hooks(&settings, &sidecar).expect("inspect after restore");
        assert!(!after_inspect.status_line.has_displaced_snapshot);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_uninstall_and_missing_snapshot_restore_guard() {
        let dir = temp_dir("uninstall_and_restore_guard");
        let settings = dir.join("settings.json");
        let sidecar = dir.join("host-displaced-hooks.json");

        // Uninstalling a missing hook is a clean no-op.
        let noop = uninstall_hook(
            &settings,
            &sidecar,
            UninstallHookRequest::new(HookKind::Title),
        )
        .expect("uninstall missing hook is no-op");
        assert!(!noop.changed);
        assert_eq!(noop.write_outcome, None);
        assert!(!settings.exists());

        install_hook(
            &settings,
            &sidecar,
            InstallHookRequest::title("agy-statusline --title", None, false),
        )
        .expect("install title");

        // Opt-in restore fails cleanly with NoDisplacedHookToRestore without mutating settings.json.
        let before_bytes = fs::read(&settings).expect("read settings before failed restore");
        let restore_err = uninstall_hook(
            &settings,
            &sidecar,
            UninstallHookRequest {
                hook: HookKind::Title,
                force: false,
                restore_previous: true,
            },
        )
        .expect_err("restore without snapshot must error");
        assert_eq!(
            restore_err,
            HookError::NoDisplacedHookToRestore {
                hook: HookKind::Title
            }
        );
        assert_eq!(
            fs::read(&settings).expect("read settings after"),
            before_bytes
        );

        // Default uninstall cleanly deletes the owned title key.
        let removed = uninstall_hook(
            &settings,
            &sidecar,
            UninstallHookRequest::new(HookKind::Title),
        )
        .expect("default uninstall removes owned title");
        assert!(removed.changed);
        assert_eq!(removed.state_after, HookState::NotInstalled);
        assert!(read_json(&settings).get("title").is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn forced_uninstall_removes_external_hook_and_sidecar_failure_aborts_before_settings_write() {
        let dir = temp_dir("forced_uninstall_and_sidecar_abort");
        let settings = dir.join("settings.json");
        let sidecar = dir.join("host-displaced-hooks.json");

        let initial_bytes = serde_json::to_vec_pretty(&json!({
            "statusLine": {
                "type": "command",
                "command": "node custom.js",
                "enabled": true
            }
        }))
        .expect("serialize initial");
        fs::write(&settings, &initial_bytes).expect("write initial");
        fs::write(&sidecar, b"{ broken sidecar json").expect("write malformed sidecar");

        // Forced install must fail when sidecar persistence fails, leaving settings.json untouched.
        let install_err = install_hook(
            &settings,
            &sidecar,
            InstallHookRequest::status_line("agy-statusline", None, true),
        )
        .expect_err("malformed sidecar must abort forced install");
        assert!(matches!(
            install_err,
            HookError::Io(HostIoError::ParseError { .. })
        ));
        assert_eq!(fs::read(&settings).expect("read settings"), initial_bytes);

        // Forced uninstall removes external hook cleanly when restore_previous is false.
        let forced_uninstall = uninstall_hook(
            &settings,
            &sidecar,
            UninstallHookRequest {
                hook: HookKind::StatusLine,
                force: true,
                restore_previous: false,
            },
        )
        .expect("forced uninstall removes external hook");
        assert!(forced_uninstall.changed);
        assert_eq!(forced_uninstall.state_after, HookState::NotInstalled);
        assert!(read_json(&settings).get("statusLine").is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn configure_and_toggle_reject_missing_external_and_invalid_hooks() {
        let dir = temp_dir("configure_toggle_guards");
        let settings = dir.join("settings.json");

        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "statusLine": true,
                "title": {
                    "type": "command",
                    "command": "echo custom-title"
                }
            }))
            .expect("serialize"),
        )
        .expect("write settings");

        assert!(matches!(
            configure_status_line(&settings, StatusLinePatch::default()),
            Err(HookError::InvalidHookShape {
                hook: HookKind::StatusLine,
                ..
            })
        ));
        assert!(matches!(
            toggle_hook(&settings, HookKind::Title, false),
            Err(HookError::ExternalCommandConflict {
                hook: HookKind::Title,
                ..
            })
        ));

        let empty_settings = dir.join("empty.json");
        assert!(matches!(
            toggle_hook(&empty_settings, HookKind::StatusLine, true),
            Err(HookError::HookNotInstalled {
                hook: HookKind::StatusLine
            })
        ));

        let _ = fs::remove_dir_all(&dir);
    }
}
