# Design

## Context

See `proposal.md` for why live Antigravity CLI payloads currently fail decoding (`sandbox: {"enabled": false}`) and suppress Vim indicators (`vim: {"mode": "NORMAL"}`). Existing canonical fixtures and mock scenarios use string `sandbox` values (`"workspace-write"`, `"read-only"`, `"danger-full-access"`) and explicit `vim.enabled` booleans.

## Goals / Non-Goals

**Goals:**
- Preserve full backward compatibility with existing string `sandbox` payloads, mocks, and golden snapshots.
- Decode live Antigravity CLI `sandbox` objects (`{"enabled": false}`, `{"enabled": true}`, or `{"enabled": true, "mode": "..."}`) losslessly with `PayloadDecodeStatus::Valid`.
- Treat `vim: {"mode": "NORMAL"}` (omitted `enabled`) as active in `vim_mode` and `modes`, while still treating `vim.enabled: false` as disabled.

**Non-Goals:**
- Changing any of the 11 canonical golden fixture files in `tests/fixtures/payloads/` or altering existing snapshot outputs.
- Adding new widgets or config options.

## Decisions

1. **Untagged enum `SandboxPayload` (`Mode(String)` | `Object(SandboxObjectPayload)`)**:
   - Chosen over a custom `Deserialize` function flattening into `Option<String>` because preserving the structured object (`enabled`, `mode`, `policy`, and `extra` map) maintains lossless round-trip serialization and forward compatibility with future Antigravity `sandbox` fields.
   - `SandboxPayload::as_str()` provides a single normalized accessor for widgets: `Mode(s)` returns the non-blank string; `Object(obj)` checks `mode`, then `policy`, then falls back to `"off"` (`enabled == Some(false)`) or `"on"` (`enabled == Some(true)`).
   - `"off"` is treated as `Severity::Normal` and `is_default_value = true` (matching Antigravity's default `{"enabled": false}`), while `"danger-full-access"` / `"full-access"` / `"unrestricted"` continue to emit `Severity::Warning`.

2. **Shared `is_vim_enabled(Option<&VimPayload>)` helper in `src/widgets/catalog/modes.rs`**:
   - Both `ModesWidget` and `VimModeWidget` share one helper: `Some(false) => false`, `Some(true) => true`, `None => clean_non_empty(vim.mode.as_deref()).is_some()`.
   - Chosen over changing `VimPayload` deserialization defaults so `VimPayload` continues to reflect exact input JSON losslessly.

## Risks / Trade-offs

- [Unrecognized non-string, non-object JSON types for `sandbox`, e.g. a number or boolean] -> Still yields `Malformed` as expected by tolerant-type rules, while `null` yields `None`.
- [Existing callers constructing `StdinPayload { sandbox: Some("...".to_owned()), .. }`] -> Update `src/widgets/mocks.rs` and unit test literals to `SandboxPayload::from_mode(...)` (or `SandboxPayload::Mode(...)`); `tests/ingest_payload_and_demand.rs` uses `.as_ref().and_then(SandboxPayload::as_str)` or `.as_deref()` if `Deref`/helper is provided.
