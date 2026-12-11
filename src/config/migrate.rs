//! Raw-JSON schema version inspection and sequential migrations.

use std::fmt;

use serde_json::{Map, Value};

use super::schema::CURRENT_SCHEMA_VERSION;

/// Result of inspecting and optionally migrating a raw JSON configuration document.
#[derive(Debug, Clone, PartialEq)]
pub struct MigrationOutcome {
    /// Migrated (or unchanged) raw JSON value ready for typed [`super::Config`] deserialization.
    pub value: Value,
    /// Schema version found in the input (`0` when `schemaVersion` was omitted or `0`).
    pub from_version: u32,
    /// Schema version after migration (`CURRENT_SCHEMA_VERSION`).
    pub to_version: u32,
    /// `true` when at least one migration step modified the document.
    pub migrated: bool,
}

/// Failure returned when a raw configuration JSON value cannot be migrated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationError {
    /// Top-level JSON document was not a JSON object.
    RootNotObject {
        /// Human-readable JSON type name found at the root.
        found: &'static str,
    },
    /// `schemaVersion` was present with an invalid type, negative number, or non-integer float.
    InvalidSchemaVersion {
        /// Description of the invalid `schemaVersion` value.
        detail: String,
    },
    /// `schemaVersion` is greater than [`CURRENT_SCHEMA_VERSION`].
    UnsupportedVersion {
        /// Schema version found in the document.
        found: u64,
        /// Maximum schema version supported by this binary.
        max_supported: u32,
    },
}

impl fmt::Display for MigrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RootNotObject { found } => {
                write!(f, "configuration root must be a JSON object, found {found}")
            }
            Self::InvalidSchemaVersion { detail } => {
                write!(f, "invalid schemaVersion: {detail}")
            }
            Self::UnsupportedVersion {
                found,
                max_supported,
            } => {
                write!(
                    f,
                    "unsupported configuration schemaVersion {found} (max supported: {max_supported})"
                )
            }
        }
    }
}

impl std::error::Error for MigrationError {}

/// Inspects raw JSON `schemaVersion` and migrates legacy payloads up to
/// [`CURRENT_SCHEMA_VERSION`].
///
/// - Missing `schemaVersion` or `"schemaVersion": 0` runs the `v0 -> v1` migration, setting
///   `schemaVersion` to `1` and normalizing legacy `lines: [[...]]` arrays into
///   `lines: [{ "widgets": [...] }]` objects while preserving all other fields.
/// - `"schemaVersion": 1` returns the document unchanged with `migrated = false`.
/// - Future versions (`schemaVersion > 1`) or invalid `schemaVersion` values return
///   [`MigrationError`].
///
/// # Errors
///
/// Returns [`MigrationError`] if the root value is not a JSON object, `schemaVersion` is not a
/// non-negative integer, or `schemaVersion` exceeds [`CURRENT_SCHEMA_VERSION`].
pub fn migrate_raw_value(mut value: Value) -> Result<MigrationOutcome, MigrationError> {
    let found_type = json_type_name(&value);
    let root = value
        .as_object_mut()
        .ok_or(MigrationError::RootNotObject { found: found_type })?;

    let from_version = match root.get("schemaVersion") {
        None => 0_u32,
        Some(raw_version) => parse_schema_version(raw_version)?,
    };

    if from_version == CURRENT_SCHEMA_VERSION {
        return Ok(MigrationOutcome {
            value,
            from_version,
            to_version: CURRENT_SCHEMA_VERSION,
            migrated: false,
        });
    }

    let mut current = from_version;
    while current < CURRENT_SCHEMA_VERSION {
        match current {
            0 => {
                migrate_v0_to_v1(root);
                current = 1;
            }
            other => {
                return Err(MigrationError::UnsupportedVersion {
                    found: u64::from(other),
                    max_supported: CURRENT_SCHEMA_VERSION,
                });
            }
        }
    }

    Ok(MigrationOutcome {
        value,
        from_version,
        to_version: CURRENT_SCHEMA_VERSION,
        migrated: true,
    })
}

fn parse_schema_version(raw: &Value) -> Result<u32, MigrationError> {
    let Some(number) = raw.as_number() else {
        return Err(MigrationError::InvalidSchemaVersion {
            detail: format!(
                "expected non-negative integer, found {}",
                json_type_name(raw)
            ),
        });
    };

    let Some(version) = number.as_u64() else {
        return Err(MigrationError::InvalidSchemaVersion {
            detail: format!("expected non-negative integer, found {number}"),
        });
    };

    if version > u64::from(CURRENT_SCHEMA_VERSION) {
        return Err(MigrationError::UnsupportedVersion {
            found: version,
            max_supported: CURRENT_SCHEMA_VERSION,
        });
    }

    u32::try_from(version).map_err(|_| MigrationError::UnsupportedVersion {
        found: version,
        max_supported: CURRENT_SCHEMA_VERSION,
    })
}

fn migrate_v0_to_v1(root: &mut Map<String, Value>) {
    root.insert(
        "schemaVersion".to_owned(),
        Value::from(CURRENT_SCHEMA_VERSION),
    );

    if let Some(Value::Array(lines)) = root.get_mut("lines") {
        for line in lines.iter_mut() {
            if let Value::Array(_) = line {
                let widgets = std::mem::replace(line, Value::Null);
                let mut line_obj = Map::new();
                line_obj.insert("widgets".to_owned(), widgets);
                *line = Value::Object(line_obj);
            }
        }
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
    use crate::config::Config;

    #[test]
    fn current_v1_document_is_unchanged() {
        let input = json!({
            "schemaVersion": 1,
            "lines": [{ "widgets": [{ "type": "model" }] }],
            "customTopField": "keep"
        });

        let outcome = migrate_raw_value(input.clone()).expect("v1 should succeed");
        assert!(!outcome.migrated);
        assert_eq!(outcome.from_version, 1);
        assert_eq!(outcome.to_version, 1);
        assert_eq!(outcome.value, input);
    }

    #[test]
    fn unversioned_v0_document_migrates_lines_and_preserves_unknown_fields() {
        let input = json!({
            "lines": [
                [{ "type": "agent_state" }, { "type": "cwd", "future_widget_flag": true }],
                [{ "type": "model" }]
            ],
            "globals": {
                "minimalist": true,
                "future_global": { "alpha": 1 }
            },
            "custom_root": "preserve-me"
        });

        let outcome = migrate_raw_value(input).expect("unversioned v0 should migrate");
        assert!(outcome.migrated);
        assert_eq!(outcome.from_version, 0);
        assert_eq!(outcome.to_version, 1);
        assert_eq!(outcome.value["schemaVersion"], json!(1));
        assert_eq!(outcome.value["custom_root"], json!("preserve-me"));
        assert_eq!(
            outcome.value["globals"]["future_global"],
            json!({ "alpha": 1 })
        );
        assert_eq!(
            outcome.value["lines"],
            json!([
                {
                    "widgets": [
                        { "type": "agent_state" },
                        { "type": "cwd", "future_widget_flag": true }
                    ]
                },
                {
                    "widgets": [
                        { "type": "model" }
                    ]
                }
            ])
        );

        let parsed: Config =
            serde_json::from_value(outcome.value).expect("migrated config should deserialize");
        assert_eq!(parsed.schema_version, 1);
        assert_eq!(parsed.lines.len(), 2);
        assert_eq!(parsed.lines[0].widgets.len(), 2);
        assert_eq!(parsed.extra.get("custom_root"), Some(&json!("preserve-me")));
    }

    #[test]
    fn explicit_v0_document_migrates_to_v1() {
        let input = json!({
            "schemaVersion": 0,
            "lines": [
                [{ "type": "git_status" }]
            ]
        });

        let outcome = migrate_raw_value(input).expect("explicit v0 should migrate");
        assert!(outcome.migrated);
        assert_eq!(outcome.from_version, 0);
        assert_eq!(outcome.to_version, 1);
        assert_eq!(outcome.value["schemaVersion"], json!(1));
        assert_eq!(
            outcome.value["lines"],
            json!([{ "widgets": [{ "type": "git_status" }] }])
        );
    }

    #[test]
    fn v0_mixed_line_objects_and_arrays_normalize_cleanly() {
        let input = json!({
            "lines": [
                [{ "type": "model" }],
                { "widgets": [{ "type": "cost" }], "gradient": "ocean" }
            ]
        });

        let outcome = migrate_raw_value(input).expect("mixed v0 should migrate");
        assert!(outcome.migrated);
        assert_eq!(
            outcome.value["lines"],
            json!([
                { "widgets": [{ "type": "model" }] },
                { "widgets": [{ "type": "cost" }], "gradient": "ocean" }
            ])
        );
    }

    #[test]
    fn rejects_unsupported_future_versions() {
        for future in [json!(2), json!(99), json!(u64::MAX)] {
            let err = migrate_raw_value(json!({ "schemaVersion": future }))
                .expect_err("future version must fail");
            assert!(matches!(
                err,
                MigrationError::UnsupportedVersion {
                    max_supported: 1,
                    ..
                }
            ));
        }
    }

    #[test]
    fn rejects_invalid_schema_version_types_and_non_object_roots() {
        let invalid_versions = [
            json!("1"),
            json!(null),
            json!(true),
            json!(-1),
            json!(1.5),
            json!([]),
            json!({}),
        ];

        for bad in invalid_versions {
            let err = migrate_raw_value(json!({ "schemaVersion": bad }))
                .expect_err("invalid schemaVersion must fail");
            assert!(matches!(err, MigrationError::InvalidSchemaVersion { .. }));
        }

        for non_obj in [json!([]), json!("hello"), json!(42), json!(null)] {
            let err = migrate_raw_value(non_obj).expect_err("non-object root must fail");
            assert!(matches!(err, MigrationError::RootNotObject { .. }));
        }
    }
}
