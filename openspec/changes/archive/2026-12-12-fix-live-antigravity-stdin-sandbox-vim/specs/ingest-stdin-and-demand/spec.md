## MODIFIED Requirements

### Requirement: Tolerant Antigravity stdin JSON payload decoding
The stdin adapter SHALL decode Antigravity CLI JSON payloads into strongly-typed structs covering all documented session, workspace, model, context window, agent runtime, subagent, account, quota, cost, sandbox, Vim, and VCS fields while preserving unrecognized top-level and nested keys and tolerating omitted or `null` values without failing.

#### Scenario: Decoding all canonical Antigravity payload fixtures
- **WHEN** each of the 11 canonical payload fixtures in `tests/fixtures/payloads/` (including minimal payloads and fixtures with unknown future fields) is decoded
- **THEN** decoding succeeds with `Valid` status, all present fields match the fixture values, and unrecognized keys are preserved in `extra` maps

#### Scenario: Decoding structured sandbox objects and omitted vim enabled flags
- **WHEN** a `stdin` JSON payload sets `"sandbox": {"enabled": false}` (or `{"enabled": true, "mode": "read-only"}` with extra keys) and `"vim": {"mode": "NORMAL"}` without `"enabled"`
- **THEN** decoding succeeds with `Valid` status, preserves unrecognized fields inside the sandbox object's `extra` map, and exposes both string and object sandbox forms through a unified accessor

#### Scenario: Null collection fields decode to empty defaults
- **WHEN** a `stdin` JSON payload explicitly sets `"subagents": null`, `"quota": null`, or `"model": null`
- **THEN** decoding succeeds with `Valid` status, `subagents` is empty, `quota` is empty, and `model` is `None`

#### Scenario: Empty or malformed stdin degrades without panicking
- **WHEN** `stdin` input is empty/whitespace-only or syntactically invalid JSON (or a non-object JSON root such as `[]` or `"hello"`)
- **THEN** decoding returns a default empty `StdinPayload` paired with `EmptyInput` or `Malformed` status without panicking
