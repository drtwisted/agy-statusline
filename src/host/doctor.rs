//! Read-only Antigravity CLI host diagnostic engine (`HostReport` and `HostDiagnostic`).

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value};

use super::command::{CommandEnv, parse_leading_executable_token};
use super::hooks::{HookInspection, HookKind, HookState, classify_hook_value};
use super::io::{HostIoError, load_settings_document, resolve_symlink_target};
use super::sidecar::{DisplacedHooksStore, SidecarHookSlot, load_displaced_hooks};

const HOOK_TYPE_COMMAND: &str = "command";
const WINDOWS_EXECUTABLE_EXTENSIONS: &[&str] = &["exe", "cmd", "bat", "com"];

/// Stable diagnostic code constants emitted in [`HostDiagnostic::code`].
pub mod diagnostic_codes {
    /// Antigravity CLI's `settings.json` does not exist yet (non-fatal).
    pub const SETTINGS_MISSING: &str = "settings.missing";
    /// `settings.json` has a symlink loop exceeding the maximum hop depth.
    pub const SETTINGS_SYMLINK_CYCLE: &str = "settings.symlink_cycle";
    /// `settings.json` contains malformed JSON syntax.
    pub const SETTINGS_INVALID_JSON: &str = "settings.invalid_json";
    /// `settings.json` parsed as JSON, but its root value is not an object (`{ ... }`).
    pub const SETTINGS_ROOT_NOT_OBJECT: &str = "settings.root_not_object";
    /// Filesystem I/O failure while resolving or reading `settings.json`.
    pub const SETTINGS_IO_ERROR: &str = "settings.io_error";
    /// `settings.json` exists but is read-only.
    pub const SETTINGS_READ_ONLY: &str = "settings.read_only";
    /// `settings.json` exists, is readable/writable, and is a valid JSON object.
    pub const SETTINGS_OK: &str = "settings.ok";

    /// The displaced-hook sidecar file (`host-displaced-hooks.json`) is malformed or unreadable.
    pub const SIDECAR_INVALID: &str = "sidecar.invalid";
    /// A displaced external hook snapshot is available in the sidecar for opt-in restore.
    pub const SIDECAR_DISPLACED_AVAILABLE: &str = "sidecar.displaced_available";

    /// The target hook key is absent or `null` in `settings.json`.
    pub const HOOK_NOT_INSTALLED: &str = "hook.not_installed";
    /// The target hook is installed, owned by `agy-statusline`, and enabled.
    pub const HOOK_INSTALLED: &str = "hook.installed";
    /// The target hook is installed but explicitly disabled (`"enabled": false`).
    pub const HOOK_DISABLED: &str = "hook.disabled";
    /// The target hook is managed by an external command.
    pub const HOOK_EXTERNAL: &str = "hook.external";
    /// The target hook is set to a boolean (`true`/`false`), which Antigravity CLI ignores.
    pub const HOOK_BOOLEAN_MISCONFIGURATION: &str = "hook.boolean_misconfiguration";
    /// The target hook has an invalid JSON shape, missing/wrong `type`, missing/empty `command`,
    /// or non-boolean `enabled`.
    pub const HOOK_INVALID_SHAPE: &str = "hook.invalid_shape";
    /// `statusLine.padding` is not a non-negative `u32` integer.
    pub const HOOK_INVALID_PADDING: &str = "hook.invalid_padding";
    /// `statusLine.stack_with_default` is not a boolean.
    pub const HOOK_INVALID_STACK_WITH_DEFAULT: &str = "hook.invalid_stack_with_default";

    /// The hook's leading executable token resolves to an existing executable file.
    pub const HOOK_COMMAND_OK: &str = "hook.command_ok";
    /// No non-empty leading executable token could be parsed from the hook's `command`.
    pub const HOOK_COMMAND_MISSING_TOKEN: &str = "hook.command_missing_token";
    /// The hook's leading executable could not be found on disk or `PATH`.
    pub const HOOK_COMMAND_NOT_FOUND: &str = "hook.command_not_found";
    /// The hook's leading executable target exists but is not executable (or is not a file).
    pub const HOOK_COMMAND_NOT_EXECUTABLE: &str = "hook.command_not_executable";
    /// The owned hook resolves to a different executable file than the active `agy-statusline` binary.
    pub const HOOK_COMMAND_STALE: &str = "hook.command_stale";
    /// Recovery hint explaining Antigravity CLI's 30-consecutive-failure session circuit breaker.
    pub const HOOK_CIRCUIT_BREAKER_HINT: &str = "hook.circuit_breaker_hint";
}

/// Severity level for a [`HostDiagnostic`], ordered `Ok < Warn < Error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    /// Healthy or informational status.
    Ok,
    /// Non-fatal condition or disabled/recovery advisory.
    Warn,
    /// Misconfiguration or missing/non-executable command that breaks hook execution.
    Error,
}

impl DiagnosticSeverity {
    /// Returns a lowercase string label for the severity (`"ok"`, `"warn"`, or `"error"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

impl fmt::Display for DiagnosticSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A single structured diagnostic emitted by [`diagnose_host`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostDiagnostic {
    /// Severity of the finding.
    pub severity: DiagnosticSeverity,
    /// Stable diagnostic identifier from [`diagnostic_codes`].
    pub code: &'static str,
    /// Associated hook slot (`Some(StatusLine | Title)`) or `None` for file-level findings.
    pub hook: Option<HookKind>,
    /// Human-readable description of the finding.
    pub message: String,
    /// Optional actionable remediation hint.
    pub remediation: Option<String>,
}

/// Complete read-only diagnostic report for Antigravity CLI's host integration state.
#[derive(Debug, Clone, PartialEq)]
pub struct HostReport {
    /// Caller-supplied `settings.json` path.
    pub settings_path: PathBuf,
    /// Resolved target path after following symlinks (`None` when symlink resolution failed).
    pub resolved_settings_path: Option<PathBuf>,
    /// Whether the resolved `settings.json` currently exists on disk.
    pub settings_exists: bool,
    /// Inspection summary for `statusLine` when `settings.json` could be loaded.
    pub status_line: Option<HookInspection>,
    /// Inspection summary for `title` when `settings.json` could be loaded.
    pub title: Option<HookInspection>,
    /// Ordered list of structured diagnostics produced during inspection.
    pub diagnostics: Vec<HostDiagnostic>,
}

impl HostReport {
    /// Returns `true` if any diagnostic has [`DiagnosticSeverity::Error`].
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|diag| diag.severity == DiagnosticSeverity::Error)
    }

    /// Returns `true` if any diagnostic has [`DiagnosticSeverity::Warn`].
    #[must_use]
    pub fn has_warnings(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|diag| diag.severity == DiagnosticSeverity::Warn)
    }

    /// Returns the highest [`DiagnosticSeverity`] across all diagnostics (or `Ok` when empty).
    #[must_use]
    pub fn overall_severity(&self) -> DiagnosticSeverity {
        self.diagnostics
            .iter()
            .map(|diag| diag.severity)
            .max()
            .unwrap_or(DiagnosticSeverity::Ok)
    }
}

/// Performs strictly read-only host diagnostics across `settings_path`, `sidecar_path`, and `env`.
///
/// Never creates, modifies, or deletes files on disk, and never executes configured hook commands.
#[must_use]
pub fn diagnose_host(settings_path: &Path, sidecar_path: &Path, env: &CommandEnv) -> HostReport {
    let mut diagnostics = Vec::new();

    let sidecar_store = match load_displaced_hooks(sidecar_path) {
        Ok(store) => store,
        Err(err) => {
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Warn,
                code: diagnostic_codes::SIDECAR_INVALID,
                hook: None,
                message: format!(
                    "Displaced-hook sidecar file {} could not be read: {err}",
                    sidecar_path.display()
                ),
                remediation: Some(format!(
                    "Inspect or repair {} manually (or remove it if stale); settings.json checks still ran.",
                    sidecar_path.display()
                )),
            });
            DisplacedHooksStore::default()
        }
    };

    let resolved_path = match resolve_symlink_target(settings_path) {
        Ok(resolved) => resolved,
        Err(HostIoError::SymlinkCycle { path, max_depth }) => {
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::SETTINGS_SYMLINK_CYCLE,
                hook: None,
                message: format!(
                    "Antigravity settings path {} has a symlink cycle exceeding {max_depth} hops.",
                    path.display()
                ),
                remediation: Some(format!(
                    "Break the symlink loop at {} so it points to a valid settings.json target.",
                    path.display()
                )),
            });
            return HostReport {
                settings_path: settings_path.to_path_buf(),
                resolved_settings_path: None,
                settings_exists: false,
                status_line: None,
                title: None,
                diagnostics,
            };
        }
        Err(err) => {
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::SETTINGS_IO_ERROR,
                hook: None,
                message: format!(
                    "Could not resolve Antigravity settings path {}: {err}",
                    settings_path.display()
                ),
                remediation: Some(String::from(
                    "Verify directory permissions and ensure the settings path is accessible.",
                )),
            });
            return HostReport {
                settings_path: settings_path.to_path_buf(),
                resolved_settings_path: None,
                settings_exists: false,
                status_line: None,
                title: None,
                diagnostics,
            };
        }
    };

    let doc = match load_settings_document(settings_path) {
        Ok(doc) => doc,
        Err(HostIoError::SymlinkCycle { path, max_depth }) => {
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::SETTINGS_SYMLINK_CYCLE,
                hook: None,
                message: format!(
                    "Antigravity settings path {} has a symlink cycle exceeding {max_depth} hops.",
                    path.display()
                ),
                remediation: Some(format!(
                    "Break the symlink loop at {} so it points to a valid settings.json target.",
                    path.display()
                )),
            });
            return HostReport {
                settings_path: settings_path.to_path_buf(),
                resolved_settings_path: None,
                settings_exists: false,
                status_line: None,
                title: None,
                diagnostics,
            };
        }
        Err(HostIoError::ParseError { path, message }) => {
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::SETTINGS_INVALID_JSON,
                hook: None,
                message: format!(
                    "Antigravity settings file {} contains invalid JSON: {message}",
                    path.display()
                ),
                remediation: Some(format!(
                    "Fix the JSON syntax in {} manually; agy-statusline will not overwrite malformed files.",
                    path.display()
                )),
            });
            return HostReport {
                settings_path: settings_path.to_path_buf(),
                resolved_settings_path: Some(resolved_path),
                settings_exists: true,
                status_line: None,
                title: None,
                diagnostics,
            };
        }
        Err(HostIoError::RootNotObject { path, found }) => {
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::SETTINGS_ROOT_NOT_OBJECT,
                hook: None,
                message: format!(
                    "Antigravity settings file {} must have a JSON object root, found {found}.",
                    path.display()
                ),
                remediation: Some(format!(
                    "Edit {} so its top-level JSON value is an object ({{ ... }}).",
                    path.display()
                )),
            });
            return HostReport {
                settings_path: settings_path.to_path_buf(),
                resolved_settings_path: Some(resolved_path),
                settings_exists: true,
                status_line: None,
                title: None,
                diagnostics,
            };
        }
        Err(err) => {
            let exists = fs::symlink_metadata(&resolved_path).is_ok();
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::SETTINGS_IO_ERROR,
                hook: None,
                message: format!(
                    "Failed to read Antigravity settings file {}: {err}",
                    resolved_path.display()
                ),
                remediation: Some(format!(
                    "Verify read permissions and file type for {}.",
                    resolved_path.display()
                )),
            });
            return HostReport {
                settings_path: settings_path.to_path_buf(),
                resolved_settings_path: Some(resolved_path),
                settings_exists: exists,
                status_line: None,
                title: None,
                diagnostics,
            };
        }
    };

    if doc.exists {
        match fs::metadata(&doc.resolved_path) {
            Ok(meta) if meta.permissions().readonly() => {
                diagnostics.push(HostDiagnostic {
                    severity: DiagnosticSeverity::Warn,
                    code: diagnostic_codes::SETTINGS_READ_ONLY,
                    hook: None,
                    message: format!(
                        "Antigravity settings file {} is read-only.",
                        doc.resolved_path.display()
                    ),
                    remediation: Some(format!(
                        "Grant write permission to {} before running install, toggle, or uninstall.",
                        doc.resolved_path.display()
                    )),
                });
            }
            Ok(_) => {
                diagnostics.push(HostDiagnostic {
                    severity: DiagnosticSeverity::Ok,
                    code: diagnostic_codes::SETTINGS_OK,
                    hook: None,
                    message: format!(
                        "Antigravity settings file {} is valid and writable.",
                        doc.resolved_path.display()
                    ),
                    remediation: None,
                });
            }
            Err(err) => {
                diagnostics.push(HostDiagnostic {
                    severity: DiagnosticSeverity::Error,
                    code: diagnostic_codes::SETTINGS_IO_ERROR,
                    hook: None,
                    message: format!(
                        "Could not inspect metadata for {}: {err}",
                        doc.resolved_path.display()
                    ),
                    remediation: Some(format!(
                        "Check filesystem permissions for {}.",
                        doc.resolved_path.display()
                    )),
                });
            }
        }
    } else {
        diagnostics.push(HostDiagnostic {
            severity: DiagnosticSeverity::Warn,
            code: diagnostic_codes::SETTINGS_MISSING,
            hook: None,
            message: format!(
                "Antigravity settings file does not exist yet at {}.",
                doc.resolved_path.display()
            ),
            remediation: Some(String::from(
                "Run `agy-statusline install` (or enable hooks in the TUI Host tab) to create settings.json.",
            )),
        });
    }

    let status_line = inspect_and_diagnose_hook(
        HookKind::StatusLine,
        doc.root.get(HookKind::StatusLine.settings_key()),
        sidecar_store.slot(SidecarHookSlot::StatusLine).is_some(),
        env,
        &mut diagnostics,
    );
    let title = inspect_and_diagnose_hook(
        HookKind::Title,
        doc.root.get(HookKind::Title.settings_key()),
        sidecar_store.slot(SidecarHookSlot::Title).is_some(),
        env,
        &mut diagnostics,
    );

    HostReport {
        settings_path: doc.path,
        resolved_settings_path: Some(doc.resolved_path),
        settings_exists: doc.exists,
        status_line: Some(status_line),
        title: Some(title),
        diagnostics,
    }
}

fn inspect_and_diagnose_hook(
    hook: HookKind,
    raw_value: Option<&Value>,
    has_displaced_snapshot: bool,
    env: &CommandEnv,
    diagnostics: &mut Vec<HostDiagnostic>,
) -> HookInspection {
    let state = classify_hook_value(hook, raw_value);
    let key = hook.settings_key();
    let mut hook_has_error = false;

    match raw_value {
        None | Some(Value::Null) => {
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Ok,
                code: diagnostic_codes::HOOK_NOT_INSTALLED,
                hook: Some(hook),
                message: format!("{key} hook is not installed."),
                remediation: Some(format!("Run `agy-statusline install` to configure {key}.")),
            });
        }
        Some(Value::Bool(flag)) => {
            hook_has_error = true;
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::HOOK_BOOLEAN_MISCONFIGURATION,
                hook: Some(hook),
                message: format!(
                    "{key} is set to boolean `{flag}`; Antigravity CLI ignores boolean {key} values."
                ),
                remediation: Some(format!(
                    "Run `agy-statusline install` to replace `{key}` with a structured {{\"type\": \"command\", \"command\": \"...\"}} object."
                )),
            });
        }
        Some(Value::Object(map)) => {
            hook_has_error = diagnose_hook_object(hook, map, &state, env, diagnostics);
        }
        Some(other) => {
            hook_has_error = true;
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::HOOK_INVALID_SHAPE,
                hook: Some(hook),
                message: format!(
                    "{key} has invalid JSON type `{}` (expected a structured command object).",
                    json_type_name(other)
                ),
                remediation: Some(format!(
                    "Run `agy-statusline install` to repair `{key}` with a structured command object."
                )),
            });
        }
    }

    if hook_has_error {
        diagnostics.push(HostDiagnostic {
            severity: DiagnosticSeverity::Warn,
            code: diagnostic_codes::HOOK_CIRCUIT_BREAKER_HINT,
            hook: Some(hook),
            message: format!(
                "Antigravity CLI disables the {key} hook for the active session after 30 consecutive failures (session circuit breaker)."
            ),
            remediation: Some(format!(
                "Fix the {key} error above, then restart `agy` to reset the 30-failure session circuit breaker."
            )),
        });
    }

    if has_displaced_snapshot {
        diagnostics.push(HostDiagnostic {
            severity: DiagnosticSeverity::Ok,
            code: diagnostic_codes::SIDECAR_DISPLACED_AVAILABLE,
            hook: Some(hook),
            message: format!(
                "A previously displaced {key} hook snapshot is stored in the sidecar and can be restored."
            ),
            remediation: Some(String::from(
                "Run `agy-statusline uninstall --restore-previous` (or use the TUI Host tab) to restore it.",
            )),
        });
    }

    HookInspection {
        hook,
        state,
        has_displaced_snapshot,
    }
}

fn diagnose_hook_object(
    hook: HookKind,
    map: &Map<String, Value>,
    state: &HookState,
    env: &CommandEnv,
    diagnostics: &mut Vec<HostDiagnostic>,
) -> bool {
    let key = hook.settings_key();
    let mut has_error = false;

    match map.get("type") {
        Some(Value::String(ty)) if ty == HOOK_TYPE_COMMAND => {}
        Some(Value::String(other)) => {
            has_error = true;
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::HOOK_INVALID_SHAPE,
                hook: Some(hook),
                message: format!("{key}.type must be \"command\", found \"{other}\"."),
                remediation: Some(format!(
                    "Set `{key}.type` to \"command\" or run `agy-statusline install --force`."
                )),
            });
        }
        Some(other) => {
            has_error = true;
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::HOOK_INVALID_SHAPE,
                hook: Some(hook),
                message: format!(
                    "{key}.type must be string \"command\", found {}.",
                    json_type_name(other)
                ),
                remediation: Some(format!(
                    "Set `{key}.type` to \"command\" or run `agy-statusline install`."
                )),
            });
        }
        None => {
            has_error = true;
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::HOOK_INVALID_SHAPE,
                hook: Some(hook),
                message: format!("{key} is missing required \"type\": \"command\" field."),
                remediation: Some(format!(
                    "Add `\"type\": \"command\"` to `{key}` or run `agy-statusline install`."
                )),
            });
        }
    }

    let command_str = match map.get("command") {
        Some(Value::String(cmd)) if !cmd.trim().is_empty() => Some(cmd.as_str()),
        Some(Value::String(_)) => {
            has_error = true;
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::HOOK_INVALID_SHAPE,
                hook: Some(hook),
                message: format!("{key}.command must not be empty or whitespace-only."),
                remediation: Some(format!(
                    "Set `{key}.command` to an executable command or run `agy-statusline install`."
                )),
            });
            None
        }
        Some(other) => {
            has_error = true;
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::HOOK_INVALID_SHAPE,
                hook: Some(hook),
                message: format!(
                    "{key}.command must be a non-empty string, found {}.",
                    json_type_name(other)
                ),
                remediation: Some(format!(
                    "Set `{key}.command` to a command string or run `agy-statusline install`."
                )),
            });
            None
        }
        None => {
            has_error = true;
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::HOOK_INVALID_SHAPE,
                hook: Some(hook),
                message: format!("{key} is missing required \"command\" field."),
                remediation: Some(format!(
                    "Run `agy-statusline install` to write a complete {key} command object."
                )),
            });
            None
        }
    };

    if let Some(enabled_val) = map.get("enabled")
        && !enabled_val.is_boolean()
    {
        has_error = true;
        diagnostics.push(HostDiagnostic {
            severity: DiagnosticSeverity::Error,
            code: diagnostic_codes::HOOK_INVALID_SHAPE,
            hook: Some(hook),
            message: format!(
                "{key}.enabled must be a boolean, found {}.",
                json_type_name(enabled_val)
            ),
            remediation: Some(format!("Set `{key}.enabled` to `true` or `false`.")),
        });
    }

    if hook == HookKind::StatusLine {
        if let Some(padding_val) = map.get("padding")
            && padding_val
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .is_none()
        {
            has_error = true;
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::HOOK_INVALID_PADDING,
                hook: Some(hook),
                message: format!(
                    "statusLine.padding must be a non-negative integer within u32 range, found {padding_val}."
                ),
                remediation: Some(String::from(
                    "Set `statusLine.padding` to a non-negative integer such as `0`.",
                )),
            });
        }

        if let Some(stack_val) = map.get("stack_with_default")
            && !stack_val.is_boolean()
        {
            has_error = true;
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::HOOK_INVALID_STACK_WITH_DEFAULT,
                hook: Some(hook),
                message: format!(
                    "statusLine.stack_with_default must be a boolean, found {}.",
                    json_type_name(stack_val)
                ),
                remediation: Some(String::from(
                    "Set `statusLine.stack_with_default` to `true` or `false`.",
                )),
            });
        }
    }

    match state {
        HookState::Installed(installed) => {
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Ok,
                code: diagnostic_codes::HOOK_INSTALLED,
                hook: Some(hook),
                message: format!(
                    "{key} hook is installed and enabled (`{}`).",
                    installed.command
                ),
                remediation: None,
            });
        }
        HookState::InstalledDisabled(installed) => {
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Warn,
                code: diagnostic_codes::HOOK_DISABLED,
                hook: Some(hook),
                message: format!(
                    "{key} hook is installed (`{}`) but disabled (\"enabled\": false).",
                    installed.command
                ),
                remediation: Some(format!(
                    "Enable `{key}` in settings.json or via the TUI Host tab."
                )),
            });
        }
        HookState::ExternalCommand {
            command, enabled, ..
        } => {
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Ok,
                code: diagnostic_codes::HOOK_EXTERNAL,
                hook: Some(hook),
                message: format!("{key} hook is managed by an external command (`{command}`)."),
                remediation: Some(format!(
                    "Pass `--force` to `install` or `uninstall` if you want agy-statusline to replace or remove this external {key} hook."
                )),
            });
            if !*enabled {
                diagnostics.push(HostDiagnostic {
                    severity: DiagnosticSeverity::Warn,
                    code: diagnostic_codes::HOOK_DISABLED,
                    hook: Some(hook),
                    message: format!("External {key} hook is disabled (\"enabled\": false)."),
                    remediation: None,
                });
            }
        }
        HookState::NotInstalled | HookState::InvalidShape { .. } => {}
    }

    if let Some(command) = command_str {
        let (cmd_error, resolved_exe) =
            check_command_executability(hook, command, env, diagnostics);
        if cmd_error {
            has_error = true;
        }
        if let Some(hook_exe) = resolved_exe
            && matches!(
                state,
                HookState::Installed(_) | HookState::InstalledDisabled(_)
            )
            && let Some(cur_exe) = env.current_exe.as_deref()
        {
            check_stale_hook_binary(hook, &hook_exe, cur_exe, diagnostics);
        }
    }

    has_error
}

fn check_stale_hook_binary(
    hook: HookKind,
    hook_exe: &Path,
    cur_exe: &Path,
    diagnostics: &mut Vec<HostDiagnostic>,
) {
    let (Ok(canon_hook), Ok(canon_cur)) = (fs::canonicalize(hook_exe), fs::canonicalize(cur_exe))
    else {
        return;
    };
    if canon_hook == canon_cur {
        return;
    }

    let key = hook.settings_key();
    let cli_cmd = match hook {
        HookKind::StatusLine => "agy-statusline install --command-strategy absolute",
        HookKind::Title => "agy-statusline install --title --command-strategy absolute",
    };
    let note_suffix = format_binary_comparison_note(&canon_hook, &canon_cur)
        .map_or_else(String::new, |note| format!(" ({note})"));
    diagnostics.push(HostDiagnostic {
        severity: DiagnosticSeverity::Warn,
        code: diagnostic_codes::HOOK_COMMAND_STALE,
        hook: Some(hook),
        message: format!(
            "{key} hook points to `{}` instead of the active binary `{}`{note_suffix}.",
            canon_hook.display(),
            canon_cur.display(),
        ),
        remediation: Some(format!(
            "Refresh the {key} hook in `[Host: agy]` or run `{cli_cmd}` to point `{key}` at `{}`.",
            canon_cur.display(),
        )),
    });
}

fn format_binary_comparison_note(hook_path: &Path, cur_path: &Path) -> Option<String> {
    let hook_meta = fs::metadata(hook_path).ok()?;
    let cur_meta = fs::metadata(cur_path).ok()?;
    let mut parts = Vec::new();

    if let (Ok(hook_mtime), Ok(cur_mtime)) = (hook_meta.modified(), cur_meta.modified()) {
        if let Ok(delta) = cur_mtime.duration_since(hook_mtime) {
            if delta.as_secs() > 0 {
                parts.push(format!(
                    "hook binary is {} older than current binary",
                    format_duration_concise(delta)
                ));
            }
        } else if let Ok(delta) = hook_mtime.duration_since(cur_mtime)
            && delta.as_secs() > 0
        {
            parts.push(format!(
                "hook binary is {} newer than current binary",
                format_duration_concise(delta)
            ));
        }
    }

    let hook_len = hook_meta.len();
    let cur_len = cur_meta.len();
    if hook_len != cur_len {
        parts.push(format!("size {hook_len} B vs {cur_len} B"));
    }

    if parts.is_empty() {
        None
    } else {
        Some(parts.join(", "))
    }
}

fn format_duration_concise(duration: Duration) -> String {
    let secs = duration.as_secs();
    if secs >= 86_400 {
        format!("{}d", secs / 86_400)
    } else if secs >= 3_600 {
        format!("{}h", secs / 3_600)
    } else if secs >= 60 {
        format!("{}m", secs / 60)
    } else {
        format!("{secs}s")
    }
}

fn check_command_executability(
    hook: HookKind,
    command: &str,
    env: &CommandEnv,
    diagnostics: &mut Vec<HostDiagnostic>,
) -> (bool, Option<PathBuf>) {
    let key = hook.settings_key();
    let Some(token) = parse_leading_executable_token(command) else {
        diagnostics.push(HostDiagnostic {
            severity: DiagnosticSeverity::Error,
            code: diagnostic_codes::HOOK_COMMAND_MISSING_TOKEN,
            hook: Some(hook),
            message: format!("{key} hook command `{command}` has no leading executable token."),
            remediation: Some(format!(
                "Update `{key}.command` to start with a valid executable path or binary name."
            )),
        });
        return (true, None);
    };

    if is_path_token(&token, env.is_windows) {
        return check_explicit_path_executable(hook, &token, env.is_windows, diagnostics);
    }

    check_path_env_executable(hook, &token, env, diagnostics)
}

fn is_path_token(token: &str, is_windows: bool) -> bool {
    if token.contains('/') || token.contains('\\') || token == "~" {
        return true;
    }
    if is_windows {
        let bytes = token.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return true;
        }
    }
    false
}

fn check_explicit_path_executable(
    hook: HookKind,
    token: &str,
    is_windows: bool,
    diagnostics: &mut Vec<HostDiagnostic>,
) -> (bool, Option<PathBuf>) {
    let key = hook.settings_key();
    let candidate = Path::new(token);
    let is_tilde = token == "~" || token.starts_with("~/") || token.starts_with("~\\");
    let is_relative = !is_tilde && candidate.is_relative();

    match resolve_explicit_candidate(candidate, is_windows) {
        ExplicitCandidateStatus::Executable(resolved_candidate) => {
            let note = if is_relative {
                " (resolved relative to current working directory; absolute paths are safer across `agy` sessions)"
            } else {
                ""
            };
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Ok,
                code: diagnostic_codes::HOOK_COMMAND_OK,
                hook: Some(hook),
                message: format!(
                    "{key} executable `{}` resolved and is executable{note}.",
                    resolved_candidate.display()
                ),
                remediation: None,
            });
            (false, Some(resolved_candidate))
        }
        ExplicitCandidateStatus::NotExecutableFile(path) => {
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::HOOK_COMMAND_NOT_EXECUTABLE,
                hook: Some(hook),
                message: format!(
                    "{key} executable `{}` exists but is not executable.",
                    path.display()
                ),
                remediation: Some(format!(
                    "Run `chmod +x {}` or reinstall with `agy-statusline install`.",
                    path.display()
                )),
            });
            (true, None)
        }
        ExplicitCandidateStatus::NotRegularFile(path) => {
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::HOOK_COMMAND_NOT_EXECUTABLE,
                hook: Some(hook),
                message: format!(
                    "{key} target `{}` is not a regular executable file.",
                    path.display()
                ),
                remediation: Some(format!(
                    "Point `{key}.command` to an executable binary file."
                )),
            });
            (true, None)
        }
        ExplicitCandidateStatus::NotFound => {
            let remediation = if is_tilde {
                format!(
                    "Replace unexpanded tilde path `{token}` with an absolute path or run `agy-statusline install`."
                )
            } else if is_relative {
                format!(
                    "Relative path `{token}` was not found from the current directory and varies across `agy` session working directories; use an absolute path or run `agy-statusline install`."
                )
            } else {
                format!(
                    "Verify `{token}` exists or run `agy-statusline install` to refresh `{key}.command`."
                )
            };
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::HOOK_COMMAND_NOT_FOUND,
                hook: Some(hook),
                message: format!("{key} executable `{token}` was not found on disk."),
                remediation: Some(remediation),
            });
            (true, None)
        }
        ExplicitCandidateStatus::IoError(err) => {
            diagnostics.push(HostDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_codes::HOOK_COMMAND_NOT_EXECUTABLE,
                hook: Some(hook),
                message: format!("{key} executable `{token}` could not be inspected: {err}"),
                remediation: Some(format!(
                    "Check directory permissions for `{token}` or run `agy-statusline install`."
                )),
            });
            (true, None)
        }
    }
}

enum ExplicitCandidateStatus {
    Executable(PathBuf),
    NotExecutableFile(PathBuf),
    NotRegularFile(PathBuf),
    NotFound,
    IoError(io::Error),
}

fn resolve_explicit_candidate(candidate: &Path, is_windows: bool) -> ExplicitCandidateStatus {
    let mut candidates = vec![candidate.to_path_buf()];
    if is_windows && candidate.extension().is_none() {
        for ext in WINDOWS_EXECUTABLE_EXTENSIONS {
            candidates.push(PathBuf::from(format!("{}.{ext}", candidate.display())));
        }
    }

    for path in candidates {
        match fs::metadata(&path) {
            Ok(meta) => {
                if !meta.is_file() {
                    return ExplicitCandidateStatus::NotRegularFile(path);
                }
                if is_metadata_executable(&meta, is_windows) {
                    return ExplicitCandidateStatus::Executable(path);
                }
                return ExplicitCandidateStatus::NotExecutableFile(path);
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return ExplicitCandidateStatus::IoError(err),
        }
    }

    ExplicitCandidateStatus::NotFound
}

fn check_path_env_executable(
    hook: HookKind,
    token: &str,
    env: &CommandEnv,
    diagnostics: &mut Vec<HostDiagnostic>,
) -> (bool, Option<PathBuf>) {
    let key = hook.settings_key();
    let Some(path_env) = env.path_env.as_deref() else {
        diagnostics.push(HostDiagnostic {
            severity: DiagnosticSeverity::Error,
            code: diagnostic_codes::HOOK_COMMAND_NOT_FOUND,
            hook: Some(hook),
            message: format!(
                "{key} executable `{token}` could not be resolved because PATH is unset."
            ),
            remediation: Some(format!(
                "Add `{token}` to PATH or run `agy-statusline install` to record an absolute binary path."
            )),
        });
        return (true, None);
    };

    let candidate_names: Vec<String> = if env.is_windows && Path::new(token).extension().is_none() {
        WINDOWS_EXECUTABLE_EXTENSIONS
            .iter()
            .map(|ext| format!("{token}.{ext}"))
            .collect()
    } else {
        vec![token.to_owned()]
    };

    let mut non_executable_candidate: Option<PathBuf> = None;

    for dir in std::env::split_paths(path_env) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        for name in &candidate_names {
            let candidate = dir.join(name);
            if let Ok(meta) = fs::metadata(&candidate) {
                if meta.is_file() && is_metadata_executable(&meta, env.is_windows) {
                    diagnostics.push(HostDiagnostic {
                        severity: DiagnosticSeverity::Ok,
                        code: diagnostic_codes::HOOK_COMMAND_OK,
                        hook: Some(hook),
                        message: format!(
                            "{key} executable `{token}` resolved on PATH ({}).",
                            candidate.display()
                        ),
                        remediation: None,
                    });
                    return (false, Some(candidate));
                }
                if non_executable_candidate.is_none() {
                    non_executable_candidate = Some(candidate);
                }
            }
        }
    }

    if let Some(found) = non_executable_candidate {
        diagnostics.push(HostDiagnostic {
            severity: DiagnosticSeverity::Error,
            code: diagnostic_codes::HOOK_COMMAND_NOT_EXECUTABLE,
            hook: Some(hook),
            message: format!(
                "{key} executable `{token}` matched {} on PATH, but it is not executable.",
                found.display()
            ),
            remediation: Some(format!(
                "Run `chmod +x {}` or configure an executable path via `agy-statusline install`.",
                found.display()
            )),
        });
        return (true, None);
    }

    diagnostics.push(HostDiagnostic {
        severity: DiagnosticSeverity::Error,
        code: diagnostic_codes::HOOK_COMMAND_NOT_FOUND,
        hook: Some(hook),
        message: format!("{key} executable `{token}` was not found on PATH."),
        remediation: Some(format!(
            "Install `{token}` onto PATH or run `agy-statusline install` to write an absolute executable path."
        )),
    });
    (true, None)
}

fn is_metadata_executable(meta: &fs::Metadata, is_windows: bool) -> bool {
    #[cfg(unix)]
    if !is_windows {
        use std::os::unix::fs::PermissionsExt;
        return (meta.permissions().mode() & 0o111) != 0;
    }

    let _ = (meta, is_windows);
    true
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
    use std::ffi::OsString;
    use std::sync::atomic::{AtomicU64, Ordering};

    use serde_json::json;

    use super::*;
    use crate::host::sidecar::{DisplacedHookSnapshot, save_displaced_hook};

    static DOCTOR_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let seq = DOCTOR_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy_statusline_host_doctor_test_{name}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp doctor test dir");
        dir
    }

    fn create_binary(dir: &Path, name: &str, executable: bool) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, b"#!/bin/sh\n").expect("write test binary");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = if executable { 0o755 } else { 0o644 };
            fs::set_permissions(&path, fs::Permissions::from_mode(mode))
                .expect("set binary permissions");
        }
        let _ = executable;
        path
    }

    fn env_with_path(bin_dir: Option<&Path>, is_windows: bool) -> CommandEnv {
        CommandEnv {
            path_env: bin_dir.map(|dir| std::env::join_paths([dir]).expect("join PATH")),
            current_exe: None,
            is_windows,
        }
    }

    fn has_code(report: &HostReport, code: &str, hook: Option<HookKind>) -> bool {
        report
            .diagnostics
            .iter()
            .any(|d| d.code == code && d.hook == hook)
    }

    #[test]
    fn severity_ordering_and_report_helpers_work() {
        assert!(DiagnosticSeverity::Ok < DiagnosticSeverity::Warn);
        assert!(DiagnosticSeverity::Warn < DiagnosticSeverity::Error);

        let report = HostReport {
            settings_path: PathBuf::from("a"),
            resolved_settings_path: Some(PathBuf::from("a")),
            settings_exists: true,
            status_line: None,
            title: None,
            diagnostics: vec![
                HostDiagnostic {
                    severity: DiagnosticSeverity::Ok,
                    code: diagnostic_codes::SETTINGS_OK,
                    hook: None,
                    message: String::from("ok"),
                    remediation: None,
                },
                HostDiagnostic {
                    severity: DiagnosticSeverity::Warn,
                    code: diagnostic_codes::HOOK_DISABLED,
                    hook: Some(HookKind::Title),
                    message: String::from("warn"),
                    remediation: None,
                },
            ],
        };
        assert!(!report.has_errors());
        assert!(report.has_warnings());
        assert_eq!(report.overall_severity(), DiagnosticSeverity::Warn);
    }

    #[test]
    fn missing_settings_file_warns_without_creating_files() {
        let dir = temp_dir("missing_settings");
        let settings = dir.join("nested/agy/settings.json");
        let sidecar = dir.join("cfg/host-displaced-hooks.json");

        let report = diagnose_host(&settings, &sidecar, &env_with_path(None, false));
        assert!(!report.settings_exists);
        assert_eq!(report.resolved_settings_path, Some(settings.clone()));
        assert!(!report.has_errors());
        assert!(report.has_warnings());
        assert_eq!(report.overall_severity(), DiagnosticSeverity::Warn);
        assert!(has_code(&report, diagnostic_codes::SETTINGS_MISSING, None));
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_NOT_INSTALLED,
            Some(HookKind::StatusLine)
        ));
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_NOT_INSTALLED,
            Some(HookKind::Title)
        ));
        assert_eq!(
            report.status_line.as_ref().map(|h| &h.state),
            Some(&HookState::NotInstalled)
        );
        assert_eq!(
            report.title.as_ref().map(|h| &h.state),
            Some(&HookState::NotInstalled)
        );
        assert!(!settings.exists());
        assert!(!dir.join("nested").exists());
        assert!(!sidecar.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_json_and_non_object_root_emit_errors_without_mutating_disk() {
        let dir = temp_dir("invalid_json");
        let bad_json = dir.join("malformed.json");
        let bad_bytes = b"{ \"statusLine\": ";
        fs::write(&bad_json, bad_bytes).expect("write malformed json");

        let sidecar = dir.join("host-displaced-hooks.json");
        let report = diagnose_host(&bad_json, &sidecar, &env_with_path(None, false));
        assert!(report.settings_exists);
        assert!(report.has_errors());
        assert_eq!(report.overall_severity(), DiagnosticSeverity::Error);
        assert!(has_code(
            &report,
            diagnostic_codes::SETTINGS_INVALID_JSON,
            None
        ));
        assert_eq!(report.status_line, None);
        assert_eq!(report.title, None);
        assert_eq!(fs::read(&bad_json).expect("read after"), bad_bytes);

        let array_json = dir.join("array.json");
        let array_bytes = b"[1, 2, 3]";
        fs::write(&array_json, array_bytes).expect("write array json");

        let array_report = diagnose_host(&array_json, &sidecar, &env_with_path(None, false));
        assert!(array_report.settings_exists);
        assert!(array_report.has_errors());
        assert!(has_code(
            &array_report,
            diagnostic_codes::SETTINGS_ROOT_NOT_OBJECT,
            None
        ));
        assert_eq!(
            fs::read(&array_json).expect("read array after"),
            array_bytes
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_cycle_and_read_only_settings_are_diagnosed_read_only() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let dir = temp_dir("symlink_and_readonly");
        let a = dir.join("a.json");
        let b = dir.join("b.json");
        symlink(&b, &a).expect("symlink a -> b");
        symlink(&a, &b).expect("symlink b -> a");
        let sidecar = dir.join("host-displaced-hooks.json");

        let cycle_report = diagnose_host(&a, &sidecar, &env_with_path(None, false));
        assert!(!cycle_report.settings_exists);
        assert_eq!(cycle_report.resolved_settings_path, None);
        assert!(cycle_report.has_errors());
        assert!(has_code(
            &cycle_report,
            diagnostic_codes::SETTINGS_SYMLINK_CYCLE,
            None
        ));

        let ro_settings = dir.join("readonly.json");
        let ro_bytes = b"{}\n";
        fs::write(&ro_settings, ro_bytes).expect("write readonly settings");
        fs::set_permissions(&ro_settings, fs::Permissions::from_mode(0o444))
            .expect("set 0444 permissions");

        let ro_report = diagnose_host(&ro_settings, &sidecar, &env_with_path(None, false));
        assert!(ro_report.settings_exists);
        assert!(!ro_report.has_errors());
        assert!(ro_report.has_warnings());
        assert!(has_code(
            &ro_report,
            diagnostic_codes::SETTINGS_READ_ONLY,
            None
        ));
        assert_eq!(fs::read(&ro_settings).expect("read ro after"), ro_bytes);

        let _ = fs::set_permissions(&ro_settings, fs::Permissions::from_mode(0o644));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn boolean_misconfiguration_and_invalid_status_line_fields_emit_specific_errors_and_breaker_hint()
     {
        let dir = temp_dir("boolean_and_fields");
        let bin_dir = dir.join("bin");
        fs::create_dir_all(&bin_dir).expect("create bin dir");
        let _bin = create_binary(&bin_dir, "agy-statusline", true);

        let settings = dir.join("settings.json");
        let sidecar = dir.join("host-displaced-hooks.json");

        // Case 1: boolean statusLine and boolean title
        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "statusLine": true,
                "title": false
            }))
            .expect("serialize bools"),
        )
        .expect("write bools");

        let bool_report = diagnose_host(&settings, &sidecar, &env_with_path(Some(&bin_dir), false));
        assert!(bool_report.has_errors());
        let sl_bool = bool_report
            .diagnostics
            .iter()
            .find(|d| {
                d.code == diagnostic_codes::HOOK_BOOLEAN_MISCONFIGURATION
                    && d.hook == Some(HookKind::StatusLine)
            })
            .expect("boolean statusLine diagnostic");
        assert_eq!(sl_bool.severity, DiagnosticSeverity::Error);
        assert!(sl_bool.message.contains("ignores boolean"));
        assert!(
            sl_bool
                .remediation
                .as_deref()
                .is_some_and(|r| r.contains("install"))
        );
        assert!(has_code(
            &bool_report,
            diagnostic_codes::HOOK_BOOLEAN_MISCONFIGURATION,
            Some(HookKind::Title)
        ));
        assert!(has_code(
            &bool_report,
            diagnostic_codes::HOOK_CIRCUIT_BREAKER_HINT,
            Some(HookKind::StatusLine)
        ));
        assert!(has_code(
            &bool_report,
            diagnostic_codes::HOOK_CIRCUIT_BREAKER_HINT,
            Some(HookKind::Title)
        ));

        // Case 2: invalid padding and stack_with_default simultaneously
        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "statusLine": {
                    "type": "command",
                    "command": "agy-statusline",
                    "padding": -1,
                    "stack_with_default": "yes"
                }
            }))
            .expect("serialize invalid fields"),
        )
        .expect("write invalid fields");

        let field_report =
            diagnose_host(&settings, &sidecar, &env_with_path(Some(&bin_dir), false));
        assert!(field_report.has_errors());
        assert!(has_code(
            &field_report,
            diagnostic_codes::HOOK_INVALID_PADDING,
            Some(HookKind::StatusLine)
        ));
        assert!(has_code(
            &field_report,
            diagnostic_codes::HOOK_INVALID_STACK_WITH_DEFAULT,
            Some(HookKind::StatusLine)
        ));
        assert!(has_code(
            &field_report,
            diagnostic_codes::HOOK_COMMAND_OK,
            Some(HookKind::StatusLine)
        ));
        assert!(has_code(
            &field_report,
            diagnostic_codes::HOOK_CIRCUIT_BREAKER_HINT,
            Some(HookKind::StatusLine)
        ));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn healthy_hook_disabled_sibling_and_sidecar_restore_availability_are_reported() {
        let dir = temp_dir("healthy_and_sidecar");
        let bin_dir = dir.join("bin");
        fs::create_dir_all(&bin_dir).expect("create bin dir");
        let _bin = create_binary(&bin_dir, "agy-statusline", true);

        let settings = dir.join("settings.json");
        let sidecar = dir.join("host-displaced-hooks.json");

        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "statusLine": {
                    "type": "command",
                    "command": "agy-statusline",
                    "enabled": true,
                    "padding": 0,
                    "stack_with_default": false
                },
                "title": {
                    "type": "command",
                    "command": "agy-statusline --title",
                    "enabled": false
                }
            }))
            .expect("serialize"),
        )
        .expect("write settings");

        save_displaced_hook(
            &sidecar,
            SidecarHookSlot::StatusLine,
            DisplacedHookSnapshot {
                displaced_at_unix: 1_700_000_000,
                original_block: json!({
                    "type": "command",
                    "command": "node old-status.js"
                }),
            },
        )
        .expect("save displaced hook");

        let report = diagnose_host(&settings, &sidecar, &env_with_path(Some(&bin_dir), false));
        assert!(!report.has_errors());
        assert!(report.has_warnings());
        assert_eq!(report.overall_severity(), DiagnosticSeverity::Warn);
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_INSTALLED,
            Some(HookKind::StatusLine)
        ));
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_COMMAND_OK,
            Some(HookKind::StatusLine)
        ));
        assert!(has_code(
            &report,
            diagnostic_codes::SIDECAR_DISPLACED_AVAILABLE,
            Some(HookKind::StatusLine)
        ));
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_DISABLED,
            Some(HookKind::Title)
        ));
        assert!(
            report
                .status_line
                .as_ref()
                .is_some_and(|h| h.has_displaced_snapshot)
        );
        assert!(
            !report
                .title
                .as_ref()
                .is_some_and(|h| h.has_displaced_snapshot)
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_sidecar_warns_without_blocking_settings_diagnostics() {
        let dir = temp_dir("malformed_sidecar");
        let bin_dir = dir.join("bin");
        fs::create_dir_all(&bin_dir).expect("create bin dir");
        let _bin = create_binary(&bin_dir, "agy-statusline", true);

        let settings = dir.join("settings.json");
        let sidecar = dir.join("host-displaced-hooks.json");

        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "statusLine": {
                    "type": "command",
                    "command": "agy-statusline",
                    "enabled": true
                }
            }))
            .expect("serialize"),
        )
        .expect("write settings");
        let bad_sidecar = b"{ broken sidecar";
        fs::write(&sidecar, bad_sidecar).expect("write malformed sidecar");

        let report = diagnose_host(&settings, &sidecar, &env_with_path(Some(&bin_dir), false));
        assert!(!report.has_errors());
        assert!(report.has_warnings());
        assert!(has_code(&report, diagnostic_codes::SIDECAR_INVALID, None));
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_INSTALLED,
            Some(HookKind::StatusLine)
        ));
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_COMMAND_OK,
            Some(HookKind::StatusLine)
        ));
        assert_eq!(fs::read(&sidecar).expect("sidecar untouched"), bad_sidecar);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn executable_checks_handle_path_non_exec_missing_and_windows_suffixes() {
        let dir = temp_dir("exec_checks");
        let bin_dir = dir.join("bin");
        fs::create_dir_all(&bin_dir).expect("create bin dir");
        let settings = dir.join("settings.json");
        let sidecar = dir.join("host-displaced-hooks.json");

        // Missing binary path -> Error + circuit breaker hint
        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "title": {
                    "type": "command",
                    "command": "/nonexistent/path/agy-statusline --title",
                    "enabled": true
                }
            }))
            .expect("serialize"),
        )
        .expect("write missing bin settings");

        let missing_report = diagnose_host(&settings, &sidecar, &env_with_path(None, false));
        assert!(missing_report.has_errors());
        assert!(has_code(
            &missing_report,
            diagnostic_codes::HOOK_COMMAND_NOT_FOUND,
            Some(HookKind::Title)
        ));
        let breaker = missing_report
            .diagnostics
            .iter()
            .find(|d| {
                d.code == diagnostic_codes::HOOK_CIRCUIT_BREAKER_HINT
                    && d.hook == Some(HookKind::Title)
            })
            .expect("circuit breaker hint");
        assert!(breaker.message.contains("30"));
        assert!(
            breaker
                .remediation
                .as_deref()
                .is_some_and(|r| r.contains("agy"))
        );

        // Non-executable file on Unix
        #[cfg(unix)]
        {
            let non_exec = create_binary(&bin_dir, "nonexec-bin", false);
            fs::write(
                &settings,
                serde_json::to_vec_pretty(&json!({
                    "statusLine": {
                        "type": "command",
                        "command": format!("'{}' --config /tmp/c.json", non_exec.display()),
                        "enabled": true
                    }
                }))
                .expect("serialize"),
            )
            .expect("write nonexec settings");

            let non_exec_report = diagnose_host(&settings, &sidecar, &env_with_path(None, false));
            assert!(non_exec_report.has_errors());
            assert!(has_code(
                &non_exec_report,
                diagnostic_codes::HOOK_COMMAND_NOT_EXECUTABLE,
                Some(HookKind::StatusLine)
            ));
            assert!(has_code(
                &non_exec_report,
                diagnostic_codes::HOOK_CIRCUIT_BREAKER_HINT,
                Some(HookKind::StatusLine)
            ));
        }

        // Windows suffix resolution (.cmd) on injected PATH when is_windows = true
        let _cmd_bin = create_binary(&bin_dir, "agy-statusline.cmd", false);
        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "statusLine": {
                    "type": "command",
                    "command": "agy-statusline",
                    "enabled": true
                }
            }))
            .expect("serialize"),
        )
        .expect("write windows bare settings");

        let win_env = CommandEnv {
            path_env: Some(OsString::from(bin_dir.as_os_str())),
            current_exe: None,
            is_windows: true,
        };
        let win_report = diagnose_host(&settings, &sidecar, &win_env);
        assert!(!win_report.has_errors());
        assert!(!win_report.has_warnings());
        assert_eq!(win_report.overall_severity(), DiagnosticSeverity::Ok);
        assert!(has_code(
            &win_report,
            diagnostic_codes::HOOK_COMMAND_OK,
            Some(HookKind::StatusLine)
        ));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn external_hook_and_missing_leading_token_are_classified_accurately() {
        let dir = temp_dir("external_and_missing_token");
        let bin_dir = dir.join("bin");
        fs::create_dir_all(&bin_dir).expect("create bin dir");
        let _node = create_binary(&bin_dir, "node", true);

        let settings = dir.join("settings.json");
        let sidecar = dir.join("host-displaced-hooks.json");

        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "statusLine": {
                    "type": "command",
                    "command": "node /tmp/my-status.js",
                    "enabled": true
                },
                "title": {
                    "type": "command",
                    "command": "\"\"",
                    "enabled": true
                }
            }))
            .expect("serialize"),
        )
        .expect("write settings");

        let report = diagnose_host(&settings, &sidecar, &env_with_path(Some(&bin_dir), false));
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_EXTERNAL,
            Some(HookKind::StatusLine)
        ));
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_COMMAND_OK,
            Some(HookKind::StatusLine)
        ));
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_COMMAND_MISSING_TOKEN,
            Some(HookKind::Title)
        ));
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_CIRCUIT_BREAKER_HINT,
            Some(HookKind::Title)
        ));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn directory_target_relative_missing_and_invalid_shape_fields_emit_errors() {
        let dir = temp_dir("dir_and_shapes");
        let sub_dir = dir.join("not_a_binary");
        fs::create_dir_all(&sub_dir).expect("create sub_dir");
        let settings = dir.join("settings.json");
        let sidecar = dir.join("host-displaced-hooks.json");

        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "statusLine": {
                    "type": "command",
                    "command": sub_dir.to_string_lossy(),
                    "enabled": "yes"
                },
                "title": {
                    "type": "legacy",
                    "command": "   "
                }
            }))
            .expect("serialize"),
        )
        .expect("write settings");

        let report = diagnose_host(&settings, &sidecar, &env_with_path(None, false));
        assert!(report.has_errors());
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_COMMAND_NOT_EXECUTABLE,
            Some(HookKind::StatusLine)
        ));
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_INVALID_SHAPE,
            Some(HookKind::StatusLine)
        ));
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_INVALID_SHAPE,
            Some(HookKind::Title)
        ));
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_CIRCUIT_BREAKER_HINT,
            Some(HookKind::StatusLine)
        ));
        assert!(has_code(
            &report,
            diagnostic_codes::HOOK_CIRCUIT_BREAKER_HINT,
            Some(HookKind::Title)
        ));

        // Relative missing command path
        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "statusLine": {
                    "type": "command",
                    "command": "./definitely-missing-relative-hook.sh",
                    "enabled": true
                }
            }))
            .expect("serialize"),
        )
        .expect("write relative settings");
        let rel_report = diagnose_host(&settings, &sidecar, &env_with_path(None, false));
        let rel_diag = rel_report
            .diagnostics
            .iter()
            .find(|d| {
                d.code == diagnostic_codes::HOOK_COMMAND_NOT_FOUND
                    && d.hook == Some(HookKind::StatusLine)
            })
            .expect("relative not found diagnostic");
        assert!(
            rel_diag
                .remediation
                .as_deref()
                .is_some_and(|r| r.contains("Relative path"))
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_hook_binary_warns_without_spawning_and_ignores_matching_none_or_external() {
        let dir = temp_dir("stale_hook_binary");
        let old_dir = dir.join("old_bin");
        let new_dir = dir.join("new_bin");
        fs::create_dir_all(&old_dir).expect("create old_bin");
        fs::create_dir_all(&new_dir).expect("create new_bin");

        let marker = dir.join("executed.marker");
        let old_bin = old_dir.join("agy-statusline");
        let new_bin = new_dir.join("agy-statusline");

        // If diagnose_host ever executed old_bin or new_bin, it would create `marker`.
        let old_script = format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display());
        let new_script = format!(
            "#!/bin/sh\n# active binary with extra bytes for size delta\ntouch '{}'\nexit 0\n",
            marker.display()
        );
        fs::write(&old_bin, &old_script).expect("write old bin");
        fs::write(&new_bin, &new_script).expect("write new bin");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&old_bin, fs::Permissions::from_mode(0o755))
                .expect("chmod old bin");
            fs::set_permissions(&new_bin, fs::Permissions::from_mode(0o755))
                .expect("chmod new bin");
        }

        let settings = dir.join("settings.json");
        let sidecar = dir.join("host-displaced-hooks.json");

        // 1. Owned statusLine on PATH (`old_bin`) and disabled owned title (`old_bin`) while `current_exe` is `new_bin` -> Warn.
        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "statusLine": {
                    "type": "command",
                    "command": "agy-statusline",
                    "enabled": true
                },
                "title": {
                    "type": "command",
                    "command": format!("'{}' --title", old_bin.display()),
                    "enabled": false
                }
            }))
            .expect("serialize stale hooks"),
        )
        .expect("write stale hooks");

        let stale_env = CommandEnv {
            path_env: Some(std::env::join_paths([&old_dir]).expect("join PATH")),
            current_exe: Some(new_bin.clone()),
            is_windows: false,
        };
        let stale_report = diagnose_host(&settings, &sidecar, &stale_env);
        assert!(
            !marker.exists(),
            "diagnose_host must execute zero subprocesses"
        );
        assert!(!stale_report.has_errors());
        assert!(stale_report.has_warnings());
        assert_eq!(stale_report.overall_severity(), DiagnosticSeverity::Warn);

        let canon_old = fs::canonicalize(&old_bin).expect("canon old");
        let canon_new = fs::canonicalize(&new_bin).expect("canon new");

        for hook in [HookKind::StatusLine, HookKind::Title] {
            let diag = stale_report
                .diagnostics
                .iter()
                .find(|d| d.code == diagnostic_codes::HOOK_COMMAND_STALE && d.hook == Some(hook))
                .expect("stale warning for owned hook");
            assert_eq!(diag.severity, DiagnosticSeverity::Warn);
            assert!(
                diag.message.contains(&canon_old.display().to_string()),
                "message should name resolved hook binary: {}",
                diag.message
            );
            assert!(
                diag.message.contains(&canon_new.display().to_string()),
                "message should name current_exe binary: {}",
                diag.message
            );
            assert!(
                diag.message.contains("size "),
                "message should include byte size comparison when sizes differ: {}",
                diag.message
            );
            let expected_cli = match hook {
                HookKind::StatusLine => "agy-statusline install --command-strategy absolute",
                HookKind::Title => "agy-statusline install --title --command-strategy absolute",
            };
            assert!(
                diag.remediation
                    .as_deref()
                    .is_some_and(|r| r.contains(expected_cli)),
                "remediation should give exact per-hook refresh command `{expected_cli}`: {:?}",
                diag.remediation
            );
        }

        // 2. Same canonical executable (including Unix symlink) -> zero stale warnings.
        #[cfg(unix)]
        {
            let link_dir = dir.join("link_bin");
            fs::create_dir_all(&link_dir).expect("create link_bin");
            let link_bin = link_dir.join("agy-statusline");
            std::os::unix::fs::symlink(&new_bin, &link_bin).expect("symlink to new_bin");

            let same_canon_env = CommandEnv {
                path_env: Some(std::env::join_paths([&link_dir]).expect("join PATH")),
                current_exe: Some(new_bin.clone()),
                is_windows: false,
            };
            fs::write(
                &settings,
                serde_json::to_vec_pretty(&json!({
                    "statusLine": {
                        "type": "command",
                        "command": "agy-statusline",
                        "enabled": true
                    }
                }))
                .expect("serialize"),
            )
            .expect("write");
            let same_report = diagnose_host(&settings, &sidecar, &same_canon_env);
            assert!(!has_code(
                &same_report,
                diagnostic_codes::HOOK_COMMAND_STALE,
                Some(HookKind::StatusLine)
            ));
            assert_eq!(same_report.overall_severity(), DiagnosticSeverity::Ok);
        }

        // 3. `current_exe: None` and synthetic non-existent `current_exe` -> zero stale warnings.
        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "statusLine": {
                    "type": "command",
                    "command": "agy-statusline",
                    "enabled": true
                }
            }))
            .expect("serialize"),
        )
        .expect("write");

        let none_report = diagnose_host(
            &settings,
            &sidecar,
            &CommandEnv {
                path_env: Some(std::env::join_paths([&old_dir]).expect("join PATH")),
                current_exe: None,
                is_windows: false,
            },
        );
        assert!(!has_code(
            &none_report,
            diagnostic_codes::HOOK_COMMAND_STALE,
            Some(HookKind::StatusLine)
        ));

        let synthetic_report = diagnose_host(
            &settings,
            &sidecar,
            &CommandEnv {
                path_env: Some(std::env::join_paths([&old_dir]).expect("join PATH")),
                current_exe: Some(dir.join("does-not-exist/agy-statusline")),
                is_windows: false,
            },
        );
        assert!(!has_code(
            &synthetic_report,
            diagnostic_codes::HOOK_COMMAND_STALE,
            Some(HookKind::StatusLine)
        ));

        // 4. External non-`agy-statusline` hook -> zero stale warnings even when `current_exe` exists.
        let ext_bin = create_binary(&old_dir, "custom-status", true);
        fs::write(
            &settings,
            serde_json::to_vec_pretty(&json!({
                "statusLine": {
                    "type": "command",
                    "command": format!("'{}' --json", ext_bin.display()),
                    "enabled": true
                }
            }))
            .expect("serialize external"),
        )
        .expect("write external");
        let ext_report = diagnose_host(&settings, &sidecar, &stale_env);
        assert!(!has_code(
            &ext_report,
            diagnostic_codes::HOOK_COMMAND_STALE,
            Some(HookKind::StatusLine)
        ));
        assert!(!marker.exists(), "diagnose_host must never spawn hooks");

        let _ = fs::remove_dir_all(&dir);
    }
}
