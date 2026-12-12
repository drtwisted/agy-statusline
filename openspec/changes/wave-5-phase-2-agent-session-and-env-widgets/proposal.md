# Proposal

## Why

Antigravity CLI exposes live agent lifecycle state, confirmation prompts, multi-agent activity, control modes, session/account metadata, line-1 transcript start time (`B1`), workspace paths, terminal width, and host memory (`D5`). Grouping these runtime, session, and environment widgets into one architectural phase delivers cohesive awareness widgets sharing the same payload/environment context contracts.

## What Changes

- **Agent Execution Widgets (`src/widgets/catalog/agent.rs`):**
  - Implement `agent_state` (`A1`), `tool_confirmation` (`A2`), `activity` (`A9` compact summary), `subagents` (`A9` standalone subagent count/roles), and `tasks` (`A9` standalone task/artifact/pending counts).
- **Modes & Control Widgets (`src/widgets/catalog/modes.rs`):**
  - Implement `modes` (`A10` combined flags), `cycle_mode` (`A10` standalone), `sandbox` (`A10` standalone), and `vim_mode` (`A10` standalone).
- **Session, Identity & Clock Widgets (`src/widgets/catalog/session.rs`):**
  - Implement `conversation_title` (`A11` standalone), `account` (`A11` email/plan tier), `cli_version` (`A11` version/product), `session_info` (`A11` session/conversation IDs & combined selector), and `session_clock` (`B1` elapsed time from `TranscriptStart` + `now_epoch_ms`).
- **Workspace & Host Environment Widgets (`src/widgets/catalog/env.rs`):**
  - Implement `cwd` (`A12`: `tilde`, `fish`, `basename`, `segments`, `project_relative`, optional `project_dir` source, cross-platform separator normalization), `terminal_width` (`A13`), and `memory` (`D5`: used/total/percent formatting via Phase 1 helpers).
- **Registry Wiring & Tests (`src/widgets/catalog/mod.rs`, `src/widgets/registry.rs`, `tests/widgets_agent_session_env.rs`):**
  - Register all 17 widgets in `WidgetRegistry::with_builtins()` with full `OptionDescriptor` metadata (including `"icon"` glyph support for presets), accurate `DataDemand` (`session_clock` -> `transcript_start`, `memory` -> `memory`), and `E7` hide signals.
  - Add unit and integration tests covering all 17 widgets across all 5 `MockScenario` states, Wave 1 payload fixtures, `raw`/`minimalist` modes, and empty/degraded contexts.
- **Out of Scope:** Model/context/tokens/quota/cost widgets (Phase 3) and Git/layout widgets (Phase 4).

## Capabilities

### New Capabilities
- `widgets-agent-session-and-env`: Built-in widgets for Antigravity agent execution, control modes, session/account/transcript clock (`B1`), working directory (`A12`), terminal width (`A13`), and host memory (`D5`).

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-5-widget-system/`.
- Depends on: `wave-5-phase-1-widget-contract-registry-and-mocks`.
- Consumed by: `wave-5-phase-4-git-and-layout-composition-widgets` (full catalog verification), Wave 6 (`src/render/`), and Wave 8 (`src/tui/`).
