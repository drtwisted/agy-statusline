# Spec Delta

## MODIFIED Requirements

### Requirement: Five deterministic canonical mock state scenarios
The mock scenario provider SHALL expose five built-in scenarios (`idle`, `working`, `tool_confirm`, `high_context`, `error`) that construct complete `RenderContext` values (stdin payload with realistic 4-bucket Antigravity quota maps `gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`, available transcript start, full Git core/worktree/remote info, and memory info) with zero filesystem or subprocess I/O.

#### Scenario: Building all five mock scenarios deterministically
- **WHEN** `MockScenario::build_context()` is called for `Idle`, `Working`, `ToolConfirm`, `HighContext`, and `Error`
- **THEN** each returns a populated deterministic `RenderContext` with distinct state-appropriate values (including `tool_confirmation_pending: true` for `ToolConfirm`, elevated context occupancy for `HighContext`, `agent_state: "ERROR"` for `Error`, realistic 4-bucket `gemini-5h`/`gemini-weekly`/`3p-5h`/`3p-weekly` quota maps covering both Gemini and 3P models, Git data, and memory metrics)
