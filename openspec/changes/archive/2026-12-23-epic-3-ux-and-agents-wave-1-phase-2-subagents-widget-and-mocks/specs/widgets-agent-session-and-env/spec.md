# Spec Delta

## MODIFIED Requirements

### Requirement: Agent execution and multi-agent activity widgets (A1, A2, A9)
The widget catalog SHALL provide `agent_state`, `tool_confirmation`, `activity`, `subagents`, and `tasks` widgets reading live agent runtime fields and rolling subagent counts from `RenderContext`, publishing declarative option metadata, reporting accurate `E7` hide signals, and emitting escape-free spans with state-appropriate severity hints.

#### Scenario: Rendering agent_state and tool_confirmation across runtime states
- **WHEN** `agent_state` and `tool_confirmation` render against `Idle`, `Working`, `ToolConfirm`, and `Error` contexts
- **THEN** `agent_state` reflects each lifecycle state with appropriate severity (`Normal`/`Success`, `Info`, `Warning`, `Critical`), and `tool_confirmation` reports `is_default_value = true` when no confirmation is pending and highlights the pending tool with `Warning` severity when `tool_confirmation_pending` is `true`

#### Scenario: Rendering subagents in default active_total_stale mode across active, zero-stale, and archived states
- **WHEN** `subagents` renders with default `mode: "active_total_stale"` against `(active=1, total=2, stale=0)`, `(active=1, total=2, stale=4)`, and `(active=0, total=0, stale=4)`
- **THEN** it emits `1/2` when `stale == 0`, emits `1/2 (4)` with the parenthesized stale suffix in `SpanRole::Paren` when `stale > 0`, and emits `0/0 (4)` when `active == 0` with `stale > 0` while preserving `active_total`, `total`, `active`, and `roles` modes

#### Scenario: Evaluating subagents hide_when signals with stale counts
- **WHEN** `subagents` renders with `hide_when: ["zero"]` or `hide_when: ["no_data"]` against `(active=0, total=0, stale=4)` versus `(active=0, total=0, stale=0)`
- **THEN** `(active=0, total=0, stale=4)` remains visible in `active_total_stale` mode (`relevant_count > 0`, `no_data = false`), whereas `(active=0, total=0, stale=0)` reports `is_zero = true` and `no_data = true` and hides cleanly

#### Scenario: Rendering activity, subagents, and tasks with zero/idle hiding
- **WHEN** `activity`, `subagents`, and `tasks` render against active and empty/zero payloads with `hide_when: ["idle"]` or `hide_when: ["zero"]`
- **THEN** active payloads surface agent name/tool, active/total/stale subagents, and task/artifact/pending counts cleanly, while zero counts or idle states hide deterministically when configured
