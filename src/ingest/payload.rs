//! Tolerant Antigravity CLI `stdin` JSON payload adapter.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Deserializes a field using `T::default()` when the JSON value is `null`.
fn deserialize_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Option::unwrap_or_default)
}

fn non_blank_str(value: Option<&str>) -> Option<&str> {
    value.filter(|s| !s.trim().is_empty())
}

/// Strongly-typed representation of the Antigravity CLI `stdin` JSON payload.
///
/// Every documented field defaults gracefully when omitted or `null`, and any unrecognized
/// future keys are preserved losslessly in [`Self::extra`].
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StdinPayload {
    /// Active working directory reported by the CLI.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// Unique identifier for the current session.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// Unique identifier for the current conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    /// Human-readable title of the active conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_title: Option<String>,
    /// Filesystem path to the JSONL conversation transcript.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transcript_path: Option<String>,
    /// Workspace directory metadata (`current_dir` and `project_dir`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<WorkspacePayload>,
    /// Antigravity CLI version string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Host product identifier (e.g., `"antigravity-cli"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    /// Live terminal width in columns reported by the host.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal_width: Option<usize>,
    /// Active LLM model metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelPayload>,
    /// Context window occupancy and current turn token usage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_window: Option<ContextWindowPayload>,
    /// Whether the conversation exceeds 200k tokens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exceeds_200k_tokens: Option<bool>,
    /// Current agent lifecycle state (e.g., `"IDLE"`, `"WORKING"`, `"TOOL_USE"`, `"ERROR"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_state: Option<String>,
    /// Active agent execution details.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<AgentPayload>,
    /// Active or recently tracked subagents.
    #[serde(
        default,
        deserialize_with = "deserialize_null_default",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub subagents: Vec<SubagentPayload>,
    /// Number of artifacts produced in the current session.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact_count: Option<u64>,
    /// Number of tasks tracked in the current session.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_count: Option<u64>,
    /// Number of pending user inputs or queued confirmations.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending_input_count: Option<u64>,
    /// Whether the agent is currently blocked on a tool confirmation prompt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_confirmation_pending: Option<bool>,
    /// Current agent cycle/approval mode (e.g., `"auto"`, `"plan"`, `"ask"`, `"manual"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cycle_mode: Option<String>,
    /// Active sandbox mode or structured policy object.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<SandboxPayload>,
    /// Vim keybinding mode state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vim: Option<VimPayload>,
    /// Authenticated user email address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// Account subscription tier (e.g., `"pro"`, `"max"`, `"enterprise"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan_tier: Option<String>,
    /// Per-model quota bucket status keyed by model ID.
    #[serde(
        default,
        deserialize_with = "deserialize_null_default",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub quota: BTreeMap<String, QuotaBucketPayload>,
    /// Accumulated session cost summary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<CostPayload>,
    /// Version control system hint reported by the host CLI.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vcs: Option<VcsPayload>,
    /// Forward-compatible map capturing unrecognized top-level JSON fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

impl StdinPayload {
    /// Returns the effective working directory with precedence:
    /// `workspace.current_dir` -> `cwd` -> `workspace.project_dir`.
    ///
    /// Blank or whitespace-only strings are skipped.
    #[must_use]
    pub fn effective_cwd(&self) -> Option<&str> {
        non_blank_str(
            self.workspace
                .as_ref()
                .and_then(|ws| ws.current_dir.as_deref()),
        )
        .or_else(|| non_blank_str(self.cwd.as_deref()))
        .or_else(|| {
            non_blank_str(
                self.workspace
                    .as_ref()
                    .and_then(|ws| ws.project_dir.as_deref()),
            )
        })
    }
}

/// Workspace path metadata nested under `stdin.workspace`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspacePayload {
    /// Active working directory inside the workspace.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_dir: Option<String>,
    /// Root project directory of the workspace.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_dir: Option<String>,
    /// Forward-compatible map capturing unrecognized workspace fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

/// Active model metadata nested under `stdin.model`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelPayload {
    /// Canonical model identifier (e.g., `"gemini-2.5-pro"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Human-readable display name (e.g., `"Gemini 2.5 Pro"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Reasoning/thinking effort tier (e.g., `"medium"`, `"high"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Forward-compatible map capturing unrecognized model fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

/// Context window token metrics nested under `stdin.context_window`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ContextWindowPayload {
    /// Cumulative input tokens consumed in the session.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_input_tokens: Option<u64>,
    /// Cumulative output tokens generated in the session.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_output_tokens: Option<u64>,
    /// Maximum context window capacity in tokens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_window_size: Option<u64>,
    /// Percentage of the context window currently occupied.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used_percentage: Option<f64>,
    /// Percentage of the context window currently remaining.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_percentage: Option<f64>,
    /// Latest turn token breakdown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_usage: Option<CurrentUsagePayload>,
    /// Forward-compatible map capturing unrecognized context window fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

/// Latest-turn token breakdown nested under `stdin.context_window.current_usage`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CurrentUsagePayload {
    /// Input tokens for the latest turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_tokens: Option<u64>,
    /// Output tokens for the latest turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_tokens: Option<u64>,
    /// Prompt-cache read input tokens for the latest turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_read_input_tokens: Option<u64>,
    /// Forward-compatible map capturing unrecognized usage fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

/// Active agent execution details nested under `stdin.agent`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentPayload {
    /// Active agent name (e.g., `"default"`, `"coder"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Name of the tool currently running or awaiting confirmation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_tool: Option<String>,
    /// Current step index within the conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step_index: Option<u64>,
    /// Error message reported when `agent_state` is `"ERROR"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    /// Forward-compatible map capturing unrecognized agent fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

/// Individual subagent summary entry inside `stdin.subagents`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SubagentPayload {
    /// Unique subagent identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Subagent role label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Current subagent execution state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// Forward-compatible map capturing unrecognized subagent fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

/// Sandbox policy metadata nested under `stdin.sandbox`.
///
/// Accepts either a policy string (e.g., `"workspace-write"`, `"read-only"`) or a
/// structured object (e.g., `{"enabled": false}` or `{"enabled": true, "mode": "read-only"}`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SandboxPayload {
    /// String policy representation (e.g., `"workspace-write"`, `"read-only"`).
    Mode(String),
    /// Structured object representation (e.g., `{"enabled": false}`).
    Object(SandboxObjectPayload),
}

impl SandboxPayload {
    /// Constructs a string-mode [`SandboxPayload`].
    #[must_use]
    pub fn from_mode(mode: impl Into<String>) -> Self {
        Self::Mode(mode.into())
    }

    /// Returns the normalized policy string for display and comparisons.
    ///
    /// For object payloads, checks `mode`, then `policy`, and finally maps `enabled`
    /// to `"off"` (`false`) or `"on"` (`true`).
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Mode(mode) => non_blank_str(Some(mode.as_str())),
            Self::Object(obj) => non_blank_str(obj.mode.as_deref())
                .or_else(|| non_blank_str(obj.policy.as_deref()))
                .or(match obj.enabled {
                    Some(false) => Some("off"),
                    Some(true) => Some("on"),
                    None => None,
                }),
        }
    }

    /// Returns whether sandboxing is enabled when determinable from the payload.
    #[must_use]
    pub fn is_enabled(&self) -> Option<bool> {
        match self {
            Self::Object(obj) => obj.enabled,
            Self::Mode(mode) => {
                let trimmed = non_blank_str(Some(mode.as_str()))?;
                Some(!matches!(
                    trimmed.to_ascii_lowercase().as_str(),
                    "off" | "disabled" | "none"
                ))
            }
        }
    }
}

/// Structured sandbox metadata when `stdin.sandbox` is a JSON object.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SandboxObjectPayload {
    /// Whether sandboxing is enabled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// Optional sandbox mode string inside the object.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// Optional policy alias inside the object.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub policy: Option<String>,
    /// Forward-compatible map capturing unrecognized sandbox fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

/// Vim input mode metadata nested under `stdin.vim`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VimPayload {
    /// Whether Vim keybindings are enabled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// Current Vim editing mode (e.g., `"NORMAL"`, `"INSERT"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// Forward-compatible map capturing unrecognized vim fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

/// Quota bucket entry inside `stdin.quota`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct QuotaBucketPayload {
    /// Remaining quota fraction in `0.0..=1.0`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_fraction: Option<f64>,
    /// Remaining quota units (integer or floating point).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_amount: Option<f64>,
    /// ISO-8601 / RFC 3339 reset timestamp string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reset_time: Option<String>,
    /// Seconds remaining until quota reset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reset_in_seconds: Option<u64>,
    /// Whether this model quota bucket is currently disabled/exhausted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disabled: Option<bool>,
    /// Forward-compatible map capturing unrecognized quota fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

/// Session cost summary nested under `stdin.cost`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CostPayload {
    /// Total estimated or billed session cost in USD.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_usd: Option<f64>,
    /// Portion of session cost attributed to subagents in USD.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subagent_usd: Option<f64>,
    /// Whether the reported cost is an estimate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimated: Option<bool>,
    /// Forward-compatible map capturing unrecognized cost fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

/// VCS hint nested under `stdin.vcs`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VcsPayload {
    /// Declared VCS type (e.g., `"git"`, `"jj"`, `"hg"`), serialized as `"type"`.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub vcs_type: Option<String>,
    /// Forward-compatible map capturing unrecognized VCS fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

/// Outcome of decoding raw `stdin` bytes into [`StdinPayload`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PayloadDecodeStatus {
    /// Input was a valid JSON object decoded into [`StdinPayload`].
    #[default]
    Valid,
    /// Input was empty or contained only ASCII whitespace.
    EmptyInput,
    /// Input was invalid UTF-8, invalid JSON, non-object JSON, or incompatible field types.
    Malformed {
        /// Diagnostic description of the decode failure.
        message: String,
    },
}

/// Result returned by [`decode_stdin_payload`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PayloadDecodeResult {
    /// Decoded payload, or `StdinPayload::default()` on empty/malformed input.
    pub payload: StdinPayload,
    /// Classification of the decode outcome.
    pub status: PayloadDecodeStatus,
}

/// Decodes raw `stdin` bytes into a tolerant [`StdinPayload`] without panicking.
///
/// - Empty or whitespace-only inputs yield [`PayloadDecodeStatus::EmptyInput`].
/// - Invalid JSON, non-object roots (e.g. `[]`, `"hello"`, `null`), or incompatible field types
///   yield [`PayloadDecodeStatus::Malformed`] paired with `StdinPayload::default()`.
/// - Valid JSON objects decode cleanly with `null` and omitted fields mapped to safe defaults
///   and unknown keys preserved in `extra`.
#[must_use]
pub fn decode_stdin_payload(raw: &[u8]) -> PayloadDecodeResult {
    if raw.iter().all(u8::is_ascii_whitespace) {
        return PayloadDecodeResult {
            payload: StdinPayload::default(),
            status: PayloadDecodeStatus::EmptyInput,
        };
    }

    let value: Value = match serde_json::from_slice(raw) {
        Ok(value) => value,
        Err(err) => {
            return PayloadDecodeResult {
                payload: StdinPayload::default(),
                status: PayloadDecodeStatus::Malformed {
                    message: err.to_string(),
                },
            };
        }
    };

    if !value.is_object() {
        return PayloadDecodeResult {
            payload: StdinPayload::default(),
            status: PayloadDecodeStatus::Malformed {
                message: "stdin JSON root must be an object".to_owned(),
            },
        };
    }

    match serde_json::from_value::<StdinPayload>(value) {
        Ok(payload) => PayloadDecodeResult {
            payload,
            status: PayloadDecodeStatus::Valid,
        },
        Err(err) => PayloadDecodeResult {
            payload: StdinPayload::default(),
            status: PayloadDecodeStatus::Malformed {
                message: err.to_string(),
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn empty_and_whitespace_stdin_return_empty_input_status() {
        for input in [b"".as_slice(), b"   \n\t\r  ".as_slice()] {
            let res = decode_stdin_payload(input);
            assert_eq!(res.status, PayloadDecodeStatus::EmptyInput);
            assert_eq!(res.payload, StdinPayload::default());
        }
    }

    #[test]
    fn malformed_and_non_object_json_degrade_without_panicking() {
        let cases = [
            b"{invalid json".as_slice(),
            b"[1, 2, 3]".as_slice(),
            b"\"hello\"".as_slice(),
            b"42".as_slice(),
            b"null".as_slice(),
            b"{\"terminal_width\": \"not-a-number\"}".as_slice(),
            &[0xff, 0xfe, 0xfd],
        ];

        for raw in cases {
            let res = decode_stdin_payload(raw);
            assert!(
                matches!(res.status, PayloadDecodeStatus::Malformed { .. }),
                "expected Malformed status for input {raw:?}, got {:?}",
                res.status
            );
            assert_eq!(res.payload, StdinPayload::default());
        }
    }

    #[test]
    fn null_and_omitted_fields_decode_to_safe_defaults() {
        let raw = br#"{
            "cwd": null,
            "session_id": "sess-null-test",
            "model": null,
            "subagents": null,
            "quota": null,
            "cost": null,
            "vcs": null
        }"#;

        let res = decode_stdin_payload(raw);
        assert_eq!(res.status, PayloadDecodeStatus::Valid);
        assert_eq!(res.payload.cwd, None);
        assert_eq!(res.payload.session_id.as_deref(), Some("sess-null-test"));
        assert_eq!(res.payload.model, None);
        assert!(res.payload.subagents.is_empty());
        assert!(res.payload.quota.is_empty());
        assert_eq!(res.payload.cost, None);
        assert_eq!(res.payload.vcs, None);
        assert_eq!(res.payload.terminal_width, None);
    }

    #[test]
    fn preserves_unknown_top_level_and_nested_fields() {
        let raw = br#"{
            "cwd": "/repo",
            "model": {
                "id": "gemini-2.5-pro",
                "future_capability": "native-tool-streaming"
            },
            "quota": {
                "gemini-2.5-pro": {
                    "remaining_fraction": 0.5,
                    "remaining_amount": 500.5,
                    "future_burst_limit": 25
                }
            },
            "vcs": {
                "type": "jj",
                "future_revision_id": "abc123"
            },
            "future_flag": true,
            "future_nested": { "k": "v" }
        }"#;

        let res = decode_stdin_payload(raw);
        assert_eq!(res.status, PayloadDecodeStatus::Valid);
        assert_eq!(res.payload.extra.get("future_flag"), Some(&json!(true)));
        assert_eq!(
            res.payload.extra.get("future_nested"),
            Some(&json!({"k": "v"}))
        );
        assert_eq!(
            res.payload
                .model
                .as_ref()
                .and_then(|m| m.extra.get("future_capability")),
            Some(&json!("native-tool-streaming"))
        );
        assert_eq!(
            res.payload
                .quota
                .get("gemini-2.5-pro")
                .and_then(|q| q.remaining_amount),
            Some(500.5)
        );
        assert_eq!(
            res.payload
                .quota
                .get("gemini-2.5-pro")
                .and_then(|q| q.extra.get("future_burst_limit")),
            Some(&json!(25))
        );
        assert_eq!(
            res.payload.vcs.as_ref().and_then(|v| v.vcs_type.as_deref()),
            Some("jj")
        );
        assert_eq!(
            res.payload
                .vcs
                .as_ref()
                .and_then(|v| v.extra.get("future_revision_id")),
            Some(&json!("abc123"))
        );
    }

    #[test]
    fn effective_cwd_follows_precedence_and_skips_blank_strings() {
        let all_set = StdinPayload {
            cwd: Some("/cwd".to_owned()),
            workspace: Some(WorkspacePayload {
                current_dir: Some("/ws/current".to_owned()),
                project_dir: Some("/ws/project".to_owned()),
                extra: BTreeMap::new(),
            }),
            ..StdinPayload::default()
        };
        assert_eq!(all_set.effective_cwd(), Some("/ws/current"));

        let blank_current = StdinPayload {
            cwd: Some("/cwd".to_owned()),
            workspace: Some(WorkspacePayload {
                current_dir: Some("   ".to_owned()),
                project_dir: Some("/ws/project".to_owned()),
                extra: BTreeMap::new(),
            }),
            ..StdinPayload::default()
        };
        assert_eq!(blank_current.effective_cwd(), Some("/cwd"));

        let only_project = StdinPayload {
            cwd: Some("".to_owned()),
            workspace: Some(WorkspacePayload {
                current_dir: None,
                project_dir: Some("/ws/project".to_owned()),
                extra: BTreeMap::new(),
            }),
            ..StdinPayload::default()
        };
        assert_eq!(only_project.effective_cwd(), Some("/ws/project"));

        let none_set = StdinPayload::default();
        assert_eq!(none_set.effective_cwd(), None);
    }

    #[test]
    fn sandbox_supports_string_and_structured_object_variants() {
        let string_res = decode_stdin_payload(br#"{"sandbox": "workspace-write"}"#);
        assert_eq!(string_res.status, PayloadDecodeStatus::Valid);
        assert_eq!(
            string_res
                .payload
                .sandbox
                .as_ref()
                .and_then(SandboxPayload::as_str),
            Some("workspace-write")
        );
        assert_eq!(
            string_res
                .payload
                .sandbox
                .as_ref()
                .and_then(SandboxPayload::is_enabled),
            Some(true)
        );

        let disabled_obj =
            decode_stdin_payload(br#"{"sandbox": {"enabled": false, "future_key": 1}}"#);
        assert_eq!(disabled_obj.status, PayloadDecodeStatus::Valid);
        assert_eq!(
            disabled_obj
                .payload
                .sandbox
                .as_ref()
                .and_then(SandboxPayload::as_str),
            Some("off")
        );
        assert_eq!(
            disabled_obj
                .payload
                .sandbox
                .as_ref()
                .and_then(SandboxPayload::is_enabled),
            Some(false)
        );
        match &disabled_obj.payload.sandbox {
            Some(SandboxPayload::Object(obj)) => {
                assert_eq!(obj.extra.get("future_key"), Some(&json!(1)));
            }
            other => panic!("expected SandboxPayload::Object, got {other:?}"),
        }

        let mode_obj =
            decode_stdin_payload(br#"{"sandbox": {"enabled": true, "mode": "read-only"}}"#);
        assert_eq!(mode_obj.status, PayloadDecodeStatus::Valid);
        assert_eq!(
            mode_obj
                .payload
                .sandbox
                .as_ref()
                .and_then(SandboxPayload::as_str),
            Some("read-only")
        );
        assert_eq!(
            mode_obj
                .payload
                .sandbox
                .as_ref()
                .and_then(SandboxPayload::is_enabled),
            Some(true)
        );

        let null_sandbox = decode_stdin_payload(br#"{"sandbox": null}"#);
        assert_eq!(null_sandbox.status, PayloadDecodeStatus::Valid);
        assert_eq!(null_sandbox.payload.sandbox, None);
    }
}
