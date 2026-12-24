//! Portable JSON export, Replace vs. RFC 7396 Merge import, and pre-import v2 safety inspection.

use std::fmt;

use serde_json::{Map, Value};

use super::migrate::{MigrationError, migrate_raw_value};
use super::schema::{CURRENT_SCHEMA_VERSION, Config};

/// Reserved root metadata key stripped during portable export and import.
pub const LOCAL_METADATA_KEY: &str = "_local";

const CUSTOM_COMMAND_WIDGET_TYPE: &str = "custom_command";
const CUSTOM_COMMANDS_TOP_KEY: &str = "custom_commands";

/// Strategy used by [`import_config`] to apply an imported JSON document onto the active [`Config`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMode {
    /// Validate (and migrate if needed) the imported JSON and replace the full configuration.
    Replace,
    /// Apply RFC 7396 JSON Merge Patch recursively onto the active configuration.
    Merge,
}

/// Structured safety warning surfaced when an imported configuration defines executable v2
/// `custom_command` widgets or top-level `custom_commands`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportSafetyWarning {
    /// JSON path locating the executable entry (e.g., `"lines[0].widgets[1]"`).
    pub location: String,
    /// Widget type or extension category (`"custom_command"`).
    pub widget_type: String,
    /// Human-readable description for CLI/TUI confirmation prompts.
    pub summary: String,
}

impl fmt::Display for ImportSafetyWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} ({}): {}",
            self.location, self.widget_type, self.summary
        )
    }
}

/// Result returned by [`import_config`] containing the resulting configuration and diagnostics.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportResult {
    /// Resulting validated configuration after Replace or RFC 7396 Merge.
    pub config: Config,
    /// Original schema version if a legacy `v0 -> v1` migration ran during import.
    pub migrated_from: Option<u32>,
    /// Pre-import safety warnings for any detected v2 `custom_command` definitions.
    pub safety_warnings: Vec<ImportSafetyWarning>,
}

/// Failure returned by [`export_portable`] or [`import_config`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferError {
    /// Input string was not valid JSON.
    JsonParse(String),
    /// Schema migration or root-type/version validation failed.
    Migration(MigrationError),
    /// Resulting JSON failed typed [`Config`] deserialization/validation.
    Validation(String),
    /// Internal configuration serialization to JSON failed.
    Serialize(String),
}

impl fmt::Display for TransferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::JsonParse(detail) => write!(f, "invalid JSON payload: {detail}"),
            Self::Migration(err) => write!(f, "{err}"),
            Self::Validation(detail) => write!(f, "configuration validation failed: {detail}"),
            Self::Serialize(detail) => write!(f, "failed to serialize configuration: {detail}"),
        }
    }
}

impl std::error::Error for TransferError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Migration(err) => Some(err),
            Self::JsonParse(_) | Self::Validation(_) | Self::Serialize(_) => None,
        }
    }
}

impl From<MigrationError> for TransferError {
    fn from(err: MigrationError) -> Self {
        Self::Migration(err)
    }
}

/// Serializes `config` into clean, pretty-printed portable JSON (`schemaVersion: 1`) with any
/// reserved [`LOCAL_METADATA_KEY`] (`"_local"`) stripped from the root object.
///
/// # Errors
///
/// Returns [`TransferError::Serialize`] if `config` cannot be encoded into JSON.
pub fn export_portable(config: &Config) -> Result<String, TransferError> {
    let mut value =
        serde_json::to_value(config).map_err(|err| TransferError::Serialize(err.to_string()))?;

    if let Some(root) = value.as_object_mut() {
        root.remove(LOCAL_METADATA_KEY);
        root.insert(
            "schemaVersion".to_owned(),
            Value::from(CURRENT_SCHEMA_VERSION),
        );
    }

    let mut formatted = serde_json::to_string_pretty(&value)
        .map_err(|err| TransferError::Serialize(err.to_string()))?;
    formatted.push('\n');
    Ok(formatted)
}

/// Inspects a parsed JSON configuration payload for future v2 `custom_command` entries in
/// `lines`, `title.widgets`, or a top-level `custom_commands` field.
#[must_use]
pub fn inspect_import_safety(raw: &Value) -> Vec<ImportSafetyWarning> {
    let mut warnings = Vec::new();
    let Some(root) = raw.as_object() else {
        return warnings;
    };

    if let Some(Value::Array(lines)) = root.get("lines") {
        for (line_idx, line) in lines.iter().enumerate() {
            match line {
                Value::Object(line_obj) => {
                    if let Some(Value::Array(widgets)) = line_obj.get("widgets") {
                        for (widget_idx, widget) in widgets.iter().enumerate() {
                            if is_custom_command_widget(widget) {
                                warnings.push(custom_command_warning(
                                    format!("lines[{line_idx}].widgets[{widget_idx}]"),
                                    widget,
                                ));
                            }
                        }
                    }
                }
                Value::Array(legacy_widgets) => {
                    for (widget_idx, widget) in legacy_widgets.iter().enumerate() {
                        if is_custom_command_widget(widget) {
                            warnings.push(custom_command_warning(
                                format!("lines[{line_idx}][{widget_idx}]"),
                                widget,
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    if let Some(Value::Object(title)) = root.get("title")
        && let Some(Value::Array(widgets)) = title.get("widgets")
    {
        for (widget_idx, widget) in widgets.iter().enumerate() {
            if is_custom_command_widget(widget) {
                warnings.push(custom_command_warning(
                    format!("title.widgets[{widget_idx}]"),
                    widget,
                ));
            }
        }
    }

    if let Some(custom_commands) = root.get(CUSTOM_COMMANDS_TOP_KEY)
        && is_non_empty_json_value(custom_commands)
    {
        warnings.push(ImportSafetyWarning {
            location: CUSTOM_COMMANDS_TOP_KEY.to_owned(),
            widget_type: CUSTOM_COMMAND_WIDGET_TYPE.to_owned(),
            summary:
                "Top-level 'custom_commands' definitions require explicit user confirmation before execution."
                    .to_owned(),
        });
    }

    warnings
}

/// Parses, migrates, safety-inspects, and applies an imported JSON configuration onto `current`
/// using either [`ImportMode::Replace`] or RFC 7396 [`ImportMode::Merge`].
///
/// # Errors
///
/// Returns [`TransferError`] if `raw_json` fails JSON parsing, is not a JSON object, declares an
/// unsupported or invalid `schemaVersion`, or produces an invalid [`Config`] after applying the
/// import mode.
pub fn import_config(
    current: &Config,
    raw_json: &str,
    mode: ImportMode,
) -> Result<ImportResult, TransferError> {
    let parsed: Value =
        serde_json::from_str(raw_json).map_err(|err| TransferError::JsonParse(err.to_string()))?;

    let (mut normalized, migrated_from) = normalize_imported_value(parsed, mode)?;

    if let Some(root) = normalized.as_object_mut() {
        root.remove(LOCAL_METADATA_KEY);
    }

    let safety_warnings = inspect_import_safety(&normalized);

    let config = match mode {
        ImportMode::Replace => serde_json::from_value::<Config>(normalized)
            .map_err(|err| TransferError::Validation(err.to_string()))?,
        ImportMode::Merge => {
            let mut base = serde_json::to_value(current)
                .map_err(|err| TransferError::Serialize(err.to_string()))?;
            merge_patch(&mut base, normalized);
            if let Some(root) = base.as_object_mut() {
                root.insert(
                    "schemaVersion".to_owned(),
                    Value::from(CURRENT_SCHEMA_VERSION),
                );
            }
            serde_json::from_value::<Config>(base)
                .map_err(|err| TransferError::Validation(err.to_string()))?
        }
    };

    Ok(ImportResult {
        config,
        migrated_from,
        safety_warnings,
    })
}

fn normalize_imported_value(
    parsed: Value,
    mode: ImportMode,
) -> Result<(Value, Option<u32>), TransferError> {
    let found_type = json_type_name(&parsed);
    let Some(root) = parsed.as_object() else {
        return Err(TransferError::Migration(MigrationError::RootNotObject {
            found: found_type,
        }));
    };

    let should_migrate = match mode {
        ImportMode::Replace => true,
        ImportMode::Merge => root.contains_key("schemaVersion") || has_legacy_array_lines(root),
    };

    if !should_migrate {
        return Ok((parsed, None));
    }

    let outcome = migrate_raw_value(parsed)?;
    let migrated_from = if outcome.migrated {
        Some(outcome.from_version)
    } else {
        None
    };

    Ok((outcome.value, migrated_from))
}

fn has_legacy_array_lines(root: &Map<String, Value>) -> bool {
    root.get("lines")
        .and_then(Value::as_array)
        .is_some_and(|lines| lines.iter().any(Value::is_array))
}

/// Applies an RFC 7396 JSON Merge Patch recursively onto `target`.
///
/// - Omitted keys in `patch` leave `target` untouched.
/// - Keys with `Value::Null` in `patch` are removed from `target` so `#[serde(default)]` restores
///   `None` or schema defaults upon deserialization.
/// - Nested JSON objects recurse; arrays and scalar values replace wholesale.
fn merge_patch(target: &mut Value, patch: Value) {
    match patch {
        Value::Object(patch_map) => {
            if !target.is_object() {
                *target = Value::Object(Map::new());
            }
            let target_map = target
                .as_object_mut()
                .expect("target guaranteed to be a JSON object");
            for (key, value) in patch_map {
                if value.is_null() {
                    target_map.remove(&key);
                } else if let Some(existing) = target_map.get_mut(&key) {
                    merge_patch(existing, value);
                } else {
                    let mut fresh = Value::Null;
                    merge_patch(&mut fresh, value);
                    target_map.insert(key, fresh);
                }
            }
        }
        non_object => {
            *target = non_object;
        }
    }
}

fn is_custom_command_widget(widget: &Value) -> bool {
    widget
        .as_object()
        .and_then(|obj| obj.get("type"))
        .and_then(Value::as_str)
        .is_some_and(|kind| kind == CUSTOM_COMMAND_WIDGET_TYPE)
}

fn custom_command_warning(location: String, widget: &Value) -> ImportSafetyWarning {
    let command_preview = widget
        .as_object()
        .and_then(|obj| obj.get("options"))
        .and_then(Value::as_object)
        .and_then(|opts| opts.get("command"))
        .and_then(Value::as_str);

    let summary = match command_preview {
        Some(cmd) => format!(
            "Executable v2 'custom_command' widget ({cmd:?}) requires confirmation before activation."
        ),
        None => "Executable v2 'custom_command' widget requires confirmation before activation."
            .to_owned(),
    };

    ImportSafetyWarning {
        location,
        widget_type: CUSTOM_COMMAND_WIDGET_TYPE.to_owned(),
        summary,
    }
}

fn is_non_empty_json_value(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Array(items) => !items.is_empty(),
        Value::Object(entries) => !entries.is_empty(),
        Value::Bool(_) | Value::Number(_) | Value::String(_) => true,
    }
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
    use serde_json::json;

    use super::*;
    use crate::config::{BasicColor, ColorSpec, LineConfig, WidgetInstance, widget_ids};

    #[test]
    fn export_portable_strips_local_metadata_and_sets_schema_version() {
        let mut cfg = Config {
            schema_version: 0,
            ..Config::default()
        };
        cfg.extra.insert(
            LOCAL_METADATA_KEY.to_owned(),
            json!({ "host": "laptop", "last_seen": 1234 }),
        );
        cfg.extra.insert("custom_theme".to_owned(), json!("nord"));

        let exported = export_portable(&cfg).expect("export should succeed");
        assert!(exported.ends_with('\n'));

        let parsed: Value = serde_json::from_str(&exported).expect("valid exported JSON");
        assert_eq!(parsed["schemaVersion"], json!(CURRENT_SCHEMA_VERSION));
        assert!(parsed.get(LOCAL_METADATA_KEY).is_none());
        assert_eq!(parsed["custom_theme"], json!("nord"));
    }

    #[test]
    fn import_replace_migrates_legacy_v0_and_rejects_future_versions() {
        let current = Config::default();
        let legacy_v0 = r#"{
            "_local": { "machine": "devbox" },
            "lines": [
                [{ "type": "agent_state" }, { "type": "model" }]
            ],
            "globals": {
                "minimalist": true
            }
        }"#;

        let imported = import_config(&current, legacy_v0, ImportMode::Replace)
            .expect("legacy v0 replace should migrate");
        assert_eq!(imported.migrated_from, Some(0));
        assert_eq!(imported.config.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(imported.config.lines.len(), 1);
        assert_eq!(imported.config.lines[0].widgets.len(), 2);
        assert!(imported.config.globals.minimalist);
        assert!(!imported.config.extra.contains_key(LOCAL_METADATA_KEY));

        let future = r#"{ "schemaVersion": 2, "lines": [] }"#;
        let err = import_config(&current, future, ImportMode::Replace)
            .expect_err("future version must fail in Replace");
        assert!(matches!(
            err,
            TransferError::Migration(MigrationError::UnsupportedVersion {
                found: 2,
                max_supported: 1
            })
        ));
    }

    #[test]
    fn import_merge_handles_omitted_explicit_defaults_null_resets_and_array_replacement() {
        let mut current = Config::default();
        current.globals.default_separator = Some(" :: ".to_owned());
        current.globals.global_bold = true;
        current.globals.fg = Some(ColorSpec::Basic(BasicColor::BrightCyan));
        current.lines = vec![LineConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                WidgetInstance::new(widget_ids::CWD),
            ],
            ..Default::default()
        }];

        // Partial merge omitting lines and default_separator, explicitly setting global_bold=false
        // (its schema default), and explicitly resetting fg to null.
        let patch_a = r#"{
            "globals": {
                "global_bold": false,
                "fg": null
            }
        }"#;

        let merged_a =
            import_config(&current, patch_a, ImportMode::Merge).expect("merge A should succeed");
        assert_eq!(merged_a.migrated_from, None);
        assert_eq!(
            merged_a.config.globals.default_separator.as_deref(),
            Some(" :: ")
        );
        assert!(!merged_a.config.globals.global_bold);
        assert_eq!(merged_a.config.globals.fg, None);
        assert_eq!(merged_a.config.lines, current.lines);

        // Explicit array replacement + legacy lines normalization in Merge mode + future rejection.
        let patch_b = r#"{
            "lines": [
                [{ "type": "model" }]
            ]
        }"#;
        let merged_b =
            import_config(&current, patch_b, ImportMode::Merge).expect("merge B should succeed");
        assert_eq!(merged_b.migrated_from, Some(0));
        assert_eq!(merged_b.config.lines.len(), 1);
        assert_eq!(merged_b.config.lines[0].widgets.len(), 1);
        assert_eq!(merged_b.config.lines[0].widgets[0].widget_type, "model");
        assert!(merged_b.config.globals.global_bold);

        let future_merge = r#"{ "schemaVersion": 9, "globals": { "minimalist": true } }"#;
        let err = import_config(&current, future_merge, ImportMode::Merge)
            .expect_err("future version must fail in Merge");
        assert!(matches!(
            err,
            TransferError::Migration(MigrationError::UnsupportedVersion {
                found: 9,
                max_supported: 1
            })
        ));
    }

    #[test]
    fn inspect_import_safety_detects_custom_commands_in_lines_title_and_top_level() {
        let payload = r#"{
            "schemaVersion": 1,
            "lines": [
                {
                    "widgets": [
                        { "type": "cwd" },
                        { "type": "custom_command", "options": { "command": "uptime" } }
                    ]
                }
            ],
            "title": {
                "widgets": [
                    { "type": "custom_command", "options": { "command": "hostname" } }
                ]
            },
            "custom_commands": {
                "uptime": { "cmd": "uptime" }
            }
        }"#;

        let raw: Value = serde_json::from_str(payload).unwrap();
        let direct = inspect_import_safety(&raw);
        assert_eq!(direct.len(), 3);
        assert_eq!(direct[0].location, "lines[0].widgets[1]");
        assert_eq!(direct[1].location, "title.widgets[0]");
        assert_eq!(direct[2].location, "custom_commands");

        let imported =
            import_config(&Config::default(), payload, ImportMode::Replace).expect("valid payload");
        assert_eq!(imported.safety_warnings, direct);

        // Null or empty custom_commands must not trigger false positives.
        let clean_null = json!({
            "schemaVersion": 1,
            "custom_commands": null
        });
        assert!(inspect_import_safety(&clean_null).is_empty());
    }

    #[test]
    fn export_and_import_preserve_caps_suppressions_and_center_mode_with_null_resets() {
        use crate::config::CenterMode;

        let mut cfg = Config::default();
        cfg.globals.start_cap = Some("\u{e0b6}".to_owned());
        cfg.globals.end_cap = Some("\u{e0b4}".to_owned());
        cfg.globals.start_cap_fg = Some(ColorSpec::Basic(BasicColor::BrightCyan));
        cfg.globals.end_cap_fg = Some(ColorSpec::Rgb {
            r: 0x1e,
            g: 0x1e,
            b: 0x2e,
        });
        cfg.globals.center_mode = CenterMode::Mirror;
        cfg.lines = vec![LineConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE)
                    .with_start_cap("")
                    .with_separator(""),
                WidgetInstance::new(widget_ids::MODEL)
                    .with_end_cap("]")
                    .with_separator(" · ")
                    .with_start_cap_fg(ColorSpec::Ansi256(75))
                    .with_end_cap_fg(ColorSpec::Basic(BasicColor::Yellow)),
            ],
            ..Default::default()
        }];

        let exported = export_portable(&cfg).expect("export should succeed");
        let replaced =
            import_config(&Config::default(), &exported, ImportMode::Replace).expect("replace ok");
        assert_eq!(replaced.config, cfg);

        // Merge with explicit JSON boolean center_mode: true -> Literal and null resets on caps.
        let merge_patch_json = r#"{
            "globals": {
                "start_cap": null,
                "start_cap_fg": null,
                "center_mode": true
            }
        }"#;
        let merged = import_config(&cfg, merge_patch_json, ImportMode::Merge).expect("merge ok");
        assert_eq!(merged.config.globals.start_cap, None);
        assert_eq!(merged.config.globals.start_cap_fg, None);
        assert_eq!(merged.config.globals.end_cap.as_deref(), Some("\u{e0b4}"));
        assert_eq!(merged.config.globals.end_cap_fg, cfg.globals.end_cap_fg);
        assert_eq!(merged.config.globals.center_mode, CenterMode::Literal);

        // Merge resetting center_mode to null restores Off.
        let reset_center = r#"{ "globals": { "center_mode": null } }"#;
        let merged_off =
            import_config(&merged.config, reset_center, ImportMode::Merge).expect("reset ok");
        assert_eq!(merged_off.config.globals.center_mode, CenterMode::Off);
    }
}
