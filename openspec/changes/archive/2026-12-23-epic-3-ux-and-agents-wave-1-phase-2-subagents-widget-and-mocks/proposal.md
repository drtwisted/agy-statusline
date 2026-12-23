# Proposal

## Why

Once the ingestion layer populates `RenderContext.subagents_tracker`, `SubagentsWidget` and the workbench mock scenarios need to surface the new `active/total (stale)` representation by default (omitting `(stale)` when zero, showing `0/0 (stale)` when active hits zero with archived subagents, and respecting `dim_parens` and `hide_when`) while keeping existing `active_total`, `total`, `active`, and `roles` modes intact.

## What Changes

- **`src/widgets/catalog/agent.rs`**:
  - Implement `SubagentsWidget::demand` returning `DataDemand { subagents_tracker: true, ..Default::default() }`.
  - Add `"active_total_stale"` as the first and default variant in `SUBAGENT_MODES` while retaining `"active_total"`, `"total"`, `"active"`, and `"roles"`.
  - Read `(active, total, stale)` from `ctx.subagents_tracker` (falling back to single-payload `(active, payload.len(), 0)` when `None`).
  - Format `"active_total_stale"` as `active/total` when `stale == 0` and `active/total` + `SpanRole::Paren(" (")` + `SpanRole::Muted(stale)` + `SpanRole::Paren(")")` when `stale > 0` (including `0/0 (stale)` when `active == 0 && total == 0 && stale > 0`).
  - Update `HideSignals` (`no_data`, `is_empty`, `is_zero`) so `(0, 0, stale > 0)` stays visible in `active_total_stale` mode while `(0, 0, 0)` hides cleanly.
  - Reuse the shared `is_subagent_active` helper from `src/ingest/`.
- **`src/widgets/mocks.rs`**: Populate realistic `subagents_tracker` snapshots on mock contexts (e.g., `Working` and `HighContext` with non-zero `stale` counts) so TUI gallery and preview tiles showcase `active/total (stale)` immediately.
- **Tests (`src/widgets/catalog/agent.rs`, `tests/widgets_agent_session_env.rs`, `tests/widgets_git_layout_and_catalog.rs`)**: Verify all 5 `subagents` modes, `dim_parens` span roles, zero-stale omission, `0/0 (stale)` visibility/hiding, registry demand parity, and updated mock expectations.

## Capabilities

### New Capabilities

### Modified Capabilities
- `widgets-agent-session-and-env`: Extend `SubagentsWidget` to default to `active_total_stale` with dimmed parenthesized stale suffix, zero-stale omission, `0/0 (stale)` archived display, and accurate `hide_when` behavior.

## Impact

- **Parent Wave:** `openspec/changes/epic-3-ux-and-agents-wave-1-agents-and-icon-fixes/`
- **Depends on:** `epic-3-ux-and-agents-wave-1-phase-1-subagents-session-tracker` (`RenderContext.subagents_tracker` and `DataDemand.subagents_tracker`).
- **Downstream consumers:** `epic-3-ux-and-agents-wave-1-phase-3-inspector-three-state-icon` and Wave 2 preview/rounded UI tests.
