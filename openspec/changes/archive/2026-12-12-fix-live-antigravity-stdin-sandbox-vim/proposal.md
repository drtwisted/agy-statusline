# Proposal

## Why

Live Antigravity CLI (`1.5.30`) `stdin` payloads emit `"sandbox": {"enabled": false}` (a JSON object) and `"vim": {"mode": "NORMAL"}` (omitting `"enabled"`). Because [`StdinPayload::sandbox`](src/ingest/payload.rs) only accepts `Option<String>`, `serde_json` fails to deserialize the entire `stdin` payload and `agy-statusline` falls back to an empty default payload (`* IDLE`), while `vim_mode` / `modes` treat Vim as disabled whenever `vim.enabled` is omitted.

## What Changes

- Accept both string policy names (e.g., `"workspace-write"`, `"read-only"`) and structured objects (e.g., `{"enabled": false}`, `{"enabled": true, "mode": "read-only"}`) for `stdin.sandbox` in `StdinPayload`.
- Update `sandbox` and `modes` widgets to derive a canonical display policy from either `SandboxPayload` variant (`"off"`/`"on"` when only `enabled` is present, or the explicit mode/policy string when provided), keeping `"off"` as non-warning default severity.
- Update `vim_mode` and `modes` widgets so Vim mode is active when `vim.enabled` is `true` OR when `vim.enabled` is omitted (`None`) and `vim.mode` is non-empty, while preserving explicit `vim.enabled == false` suppression.
- Add unit and integration tests covering live Antigravity `sandbox` object and `vim` omitted-`enabled` payloads alongside existing string fixtures.

## Capabilities

### New Capabilities

### Modified Capabilities
- `ingest-stdin-and-demand`: Tolerate both string and structured object forms for `stdin.sandbox` while preserving unknown nested fields in `extra`.
- `data-ingestion-and-cache`: Update the umbrella stdin JSON payload decoding specification to accept structured `sandbox` objects alongside string policies.
- `widgets-agent-session-and-env`: Update `sandbox`, `vim_mode`, and `modes` widget requirements to render structured `sandbox` objects and `vim` payloads with omitted `enabled` and non-empty `mode`.

## Impact

- `src/ingest/payload.rs` (`SandboxPayload`, `SandboxObjectPayload`, `StdinPayload::sandbox`)
- `src/widgets/catalog/modes.rs` (`ModesWidget`, `SandboxWidget`, `VimModeWidget`)
- `src/widgets/mocks.rs` and `tests/ingest_payload_and_demand.rs`
- `openspec/specs/ingest-stdin-and-demand/spec.md`, `openspec/specs/data-ingestion-and-cache/spec.md`, `openspec/specs/widgets-agent-session-and-env/spec.md`
