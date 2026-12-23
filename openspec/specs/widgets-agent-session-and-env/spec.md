# widgets-agent-session-and-env Specification

## Purpose

Defines the 17 built-in Antigravity runtime, control mode, session/identity/transcript-clock (`B1`), and workspace/host environment (`A12`, `A13`, `D5`) widgets registered in `WidgetRegistry::with_builtins()`.

## Requirements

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

### Requirement: Control mode and flag widgets (A10)
The widget catalog SHALL provide `modes`, `cycle_mode`, `sandbox`, and `vim_mode` widgets surfacing Antigravity cycle mode, sandbox policy, and Vim editing state both as standalone tiles and as a configurable combined pill.

#### Scenario: Rendering standalone vim_mode, cycle_mode, sandbox, and composite modes
- **WHEN** `vim_mode` renders with `vim.enabled == false` vs. `true` (`"NORMAL"`) or omitted `vim.enabled` with non-empty `vim.mode`, and `cycle_mode`, `sandbox`, and `modes` render against populated string/object `sandbox` payloads (`"workspace-write"`, `"read-only"`, `{"enabled": false}`, `{"enabled": true, "mode": "read-only"}`) and omitted mode fields
- **THEN** `vim_mode` reports `is_empty`/`is_default_value` when `vim.enabled == false` (or when both `enabled` and `mode` are absent) and renders the active Vim mode when `vim.enabled == true` or when `vim.enabled` is omitted with a non-empty `vim.mode`, while `cycle_mode`, `sandbox`, and `modes` format active flags (mapping `{"enabled": false}` to `"off"` with `Normal` severity and `{"enabled": true}` without a mode string to `"on"`) and respect `raw`/`minimalist` and `hide_when`

### Requirement: Session identity, account, CLI version, and transcript clock widgets (A11, B1)
The widget catalog SHALL provide `conversation_title`, `account`, `cli_version`, `session_info`, and `session_clock` widgets, with `session_clock` declaring `DataDemand::transcript_start = true` and computing elapsed session duration deterministically from `TranscriptStart::Available` and `RenderContext::now_epoch_ms`.

#### Scenario: Formatting session_clock across Available, Pending, and Invalid transcript states
- **WHEN** `session_clock` renders against `TranscriptStart::Available`, `TranscriptStart::Pending`, and `TranscriptStart::Invalid`
- **THEN** `Available` formats elapsed duration (`now_epoch_ms.saturating_sub(created_at_epoch_ms)`) deterministically without panicking on clock skew, while `Pending` and `Invalid` report `no_data = true` and degrade cleanly

#### Scenario: Rendering conversation_title, account, cli_version, and session_info
- **WHEN** `conversation_title`, `account`, `cli_version`, and `session_info` render with configured options (such as truncation length, `account` display mode `email | plan | both`, and `session_info` field selector)
- **THEN** each widget emits escape-free visible text matching the selected metadata field and respects `NoData`/`Empty` hiding when fields are absent

### Requirement: Workspace path, terminal width, and host memory widgets (A12, A13, D5)
The widget catalog SHALL provide `cwd`, `terminal_width`, and `memory` widgets, with `memory` declaring `DataDemand::memory = true` and formatting host RAM via shared `E6` byte/percentage helpers.

#### Scenario: Formatting cwd across path styles and cross-platform separators
- **WHEN** `cwd` renders POSIX or Windows-style paths under `tilde`, `fish`, `basename`, `segments`, and `project_relative` styles (including root paths and injected `RenderEvalOptions::home_dir`)
- **THEN** `cwd` abbreviates paths deterministically without panicking and supports switching between `current_dir`/`cwd` and `project_dir`

#### Scenario: Rendering terminal_width and host memory with E6 formatting
- **WHEN** `terminal_width` renders with present or omitted `terminal_width` and `memory` renders with present or omitted `RenderContext.memory`
- **THEN** `terminal_width` displays column width cleanly, `memory` displays used/total/percentage respecting `NumberFormatConfig` and severity thresholds, and both report `no_data = true` when unavailable

### Requirement: Built-in registry wiring for all 17 runtime, session, and environment widgets
`WidgetRegistry::with_builtins()` SHALL register all 17 Phase 2 widgets with unique canonical IDs, accurate `WidgetCategory` assignments, searchable keywords, `"icon"` glyph support where applicable, and panic-free rendering across all five mock scenarios and empty contexts.

#### Scenario: Querying and rendering all 17 built-in Phase 2 widgets
- **WHEN** `WidgetRegistry::with_builtins()` is queried for each of the 17 Phase 2 widget IDs and rendered against all 5 `MockScenario` contexts, Wave 1 payload fixtures, and `RenderContext::default()`
- **THEN** every widget resolves cleanly, emits zero raw ANSI/OSC 8 escape sequences, and never panics
