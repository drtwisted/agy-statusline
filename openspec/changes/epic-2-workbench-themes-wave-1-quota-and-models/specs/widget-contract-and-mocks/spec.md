# Spec Delta

## MODIFIED Requirements

### Requirement: Five deterministic canonical mock state scenarios
The mock scenario provider SHALL expose five built-in scenarios (`idle`, `working`, `tool_confirm`, `high_context`, `error`) constructing complete `RenderContext` values showcasing Google's **Gemini Helium**, **Gemini Neon**, and **Gemini Carbon** (`1_048_576` context window, 4-bucket Antigravity quota maps, transcript start, Git info, and memory info) with zero filesystem or subprocess I/O.

#### Scenario: Building all five mock scenarios deterministically
- **WHEN** `MockScenario::build_context()` is called for `Idle`, `Working`, `ToolConfirm`, `HighContext`, and `Error`
- **THEN** `Idle` emits `Gemini Helium` (`low`), `Working` emits `Gemini Neon` (`high`), `ToolConfirm` emits `Gemini Carbon` (`medium`, `tool_confirmation_pending: true`), `HighContext` emits `Gemini Neon` (`xhigh`, `88.4%` of `1_048_576`, warning quota headroom), and `Error` emits `Gemini Carbon` (`high`, `98.2%` of `1_048_576`, `agent_state: "ERROR"`, critical quota headroom) with realistic 4-bucket quota maps, Git data, and memory metrics
