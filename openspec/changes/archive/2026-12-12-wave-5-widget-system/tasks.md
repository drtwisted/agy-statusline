# Tasks

## 1. Wave 5 Phase Handoff Scaffolding

- [x] 1.1 Scaffold all 4 atomic Wave 5 phase handoff OpenSpec changes (`wave-5-phase-1-widget-contract-registry-and-mocks`, `wave-5-phase-2-agent-session-and-env-widgets`, `wave-5-phase-3-model-context-and-budget-widgets`, and `wave-5-phase-4-git-and-layout-composition-widgets`) as proposal-only handoffs and verify they appear in `openspec list --json`

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Complete `wave-5-phase-1-widget-contract-registry-and-mocks` (core `Widget` trait, `WidgetDescriptor`/`OptionDescriptor` metadata, structured `WidgetOutput` spans/hyperlinks, `E7` conditional hiding, shared `E6` numeric/duration/byte formatters, `WidgetRegistry` + v2 seam, 5 canonical Mock State Scenarios, and additive `widget_ids::ALL` + `DataDemand` updates); verify with `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate wave-5-phase-1-widget-contract-registry-and-mocks --strict`
- [x] 2.2 Complete `wave-5-phase-2-agent-session-and-env-widgets` (`Depends on: wave-5-phase-1-widget-contract-registry-and-mocks`; implement and register agent runtime, modes, session/identity/clock `B1`, and workspace/host environment widgets: `agent_state`, `tool_confirmation`, `activity`, `subagents`, `tasks`, `modes`, `cycle_mode`, `sandbox`, `vim_mode`, `conversation_title`, `account`, `cli_version`, `session_info`, `session_clock`, `cwd`, `terminal_width`, `memory`); verify with `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate wave-5-phase-2-agent-session-and-env-widgets --strict`
- [x] 2.3 Complete `wave-5-phase-3-model-context-and-budget-widgets` (`Depends on: wave-5-phase-1-widget-contract-registry-and-mocks`; implement and register model telemetry, context occupancy, and usage/budget widgets: `model`, `context_window`, `context_bar`, `tokens`, `quota` with dynamic multi-bucket selection, and `cost`); verify with `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate wave-5-phase-3-model-context-and-budget-widgets --strict`
- [x] 2.4 Complete `wave-5-phase-4-git-and-layout-composition-widgets` (`Depends on: wave-5-phase-1-widget-contract-registry-and-mocks`, `wave-5-phase-2-agent-session-and-env-widgets`, `wave-5-phase-3-model-context-and-budget-widgets`; implement and register Git VCS widgets `git_status`, `git_branch`, `git_changes`, `git_worktree`, `git_remote` and layout/composition widgets `custom_text`, `custom_symbol`, `separator`, `flex_spacer`, `link`, plus full 33-widget catalog, demand, preset, and mock/fixture integration tests); verify with `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate wave-5-phase-4-git-and-layout-composition-widgets --strict`

## Workflow follow-up

- Execute each generated `wave-5-phase-<P>-<slug>` change in dependency order via `apply-wave` (Phases 2 and 3 depend only on Phase 1; Phase 4 lands the remaining widgets plus full 33-widget catalog verification).
- Once all 4 phases are checked off, validate `wave-5-widget-system --strict`, sync `widget-system` to `openspec/specs/widget-system/spec.md`, archive `wave-5-widget-system`, and run `decisions.py sync --change wave-5-widget-system`.
