## MODIFIED Requirements

### Requirement: Tolerant Antigravity stdin JSON payload decoding
The ingestion layer SHALL decode Antigravity CLI `stdin` JSON payloads covering all documented session, workspace, model, context window, agent runtime, subagent, account, quota, cost, sandbox, Vim, and VCS fields, tolerating both string and structured-object `sandbox` shapes as well as omitted, `null`, and unrecognized future fields without failing or panicking.

#### Scenario: Decoding a complete Antigravity payload with unknown future fields
- **WHEN** a `stdin` JSON payload containing all documented fields plus unrecognized top-level and nested keys is decoded
- **THEN** all recognized fields populate the normalized payload structure accurately and unrecognized keys are preserved or safely ignored without error

#### Scenario: Decoding live Antigravity payload with sandbox object and vim mode
- **WHEN** a `stdin` JSON payload contains `"sandbox": {"enabled": false}` and `"vim": {"mode": "NORMAL"}` alongside session, model, context window, and quota fields
- **THEN** decoding succeeds with `Valid` status without falling back to an empty default payload

#### Scenario: Decoding minimal, empty, or malformed stdin input
- **WHEN** `stdin` contains a minimal JSON object with omitted optional fields, empty input, or syntactically invalid JSON
- **THEN** the adapter returns a safe normalized payload (or structured degraded diagnostic alongside an empty default payload) without panicking
