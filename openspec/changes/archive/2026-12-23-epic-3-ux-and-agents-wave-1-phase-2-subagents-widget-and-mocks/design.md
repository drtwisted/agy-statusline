# Design

## Context

See `proposal.md` and parent wave design (`openspec/changes/epic-3-ux-and-agents-wave-1-agents-and-icon-fixes/design.md`). Phase 1 landed `RenderContext.subagents_tracker`, `DataDemand.subagents_tracker`, `SubagentsWidget::demand`, and `crate::ingest::is_subagent_active`. Phase 2 wires `SubagentsWidget::render` and `MockScenario` contexts to consume `RenderContext.subagents_tracker` cleanly.

## Goals / Non-Goals

**Goals:**
- Make `"active_total_stale"` the first and default variant of `SUBAGENT_MODES` while keeping `"active_total"`, `"total"`, `"active"`, and `"roles"` fully functional.
- Emit `active/total` as `SpanRole::Value`, followed (only when `stale > 0`) by `" "` (`Normal`), `"("` (`Paren`), `<stale>` (`Muted`), `")"` (`Paren`) — matching `ModelWidget`'s parenthesized effort pattern so `dim_parens` dims cleanly.
- Consume `ctx.subagents_tracker` (falling back to `(active_from_payload, payload.len(), 0)` when `None`) across `active_total_stale`, `active_total`, `total`, and `active` modes, and deduplicate `is_subagent_active` by importing `crate::ingest::is_subagent_active`.
- Populate realistic `subagents_tracker` snapshots on `MockScenario` contexts (`Working`: `active=1, total=2, stale=2`; `HighContext`: `active=2, total=3, stale=4`; `ToolConfirm`: `active=1, total=1, stale=0`; `Idle`/`Error`: `None` or `(0,0,0)`) so TUI previews showcase `active/total (stale)`.

**Non-Goals:**
- Modifying `ActivityWidget` (deferred behind `RenderContext.subagents_tracker`).
- Touching `src/tui/inspector.rs` (owned by Phase 3).

## Decisions

### 1. Span emission and `HideSignals` for `active_total_stale`
- Resolve `(active, total, stale)`:
  - If `Some(snap) = ctx.subagents_tracker`: `(snap.active, snap.total, snap.stale)`
  - Else: `(payload.iter().filter(|s| is_subagent_active(s)).count(), payload.len(), 0)`
- Mode outputs:
  - `"active_total_stale"` (default): `value = format!("{}/{}", format_u64(active), format_u64(total))`; if `stale > 0`, append `OutputSpan::normal(" ")`, `OutputSpan::paren("(")`, `OutputSpan::muted(format_u64(stale))`, `OutputSpan::paren(")")`. `relevant_count = total.saturating_add(stale).max(active)`.
  - `"active_total"`: `value = format!("{}/{}", format_u64(active), format_u64(total))`, `relevant_count = total.max(active)`.
  - `"total"`: `value = format_u64(total)`, `relevant_count = total`.
  - `"active"`: `value = format_u64(active)`, `relevant_count = active`.
  - `"roles"`: unchanged (reads `ctx.payload.subagents` roles/IDs).
- `HideSignals`:
  - `has_tracker_data = match mode { "active_total_stale" => active > 0 || total > 0 || stale > 0, "roles" => !roles.is_empty(), _ => active > 0 || total > 0 }`.
  - `signals.no_data = ctx.payload.subagents.is_empty() && !has_tracker_data`.
  - `signals.is_empty = (ctx.payload.subagents.is_empty() && !has_tracker_data) || (mode == "roles" && roles.is_empty())`.
  - `signals.is_zero = relevant_count == 0`.
- Severity: `Severity::Info` when `active > 0`, `Severity::Normal` otherwise.

### 2. MockScenario `subagents_tracker` values and snapshot impact
- `MockScenario::Working` (1 active, 1 idle in payload): `subagents_tracker: Some(SubagentsTrackerSnapshot { active: 1, total: 2, stale: 2 })` -> renders `sub 1/2 (2)`.
- `MockScenario::HighContext` (2 active, 1 idle in payload): `subagents_tracker: Some(SubagentsTrackerSnapshot { active: 2, total: 3, stale: 4 })` -> renders `sub 2/3 (4)`.
- `MockScenario::ToolConfirm` (1 active in payload): `subagents_tracker: Some(SubagentsTrackerSnapshot { active: 1, total: 1, stale: 0 })` -> renders `sub 1/1`.
- `MockScenario::Idle` and `MockScenario::Error`: `subagents_tracker: None` (0 subagents).
- Audit any existing tests/snapshots asserting `sub 1/2` on `MockScenario::Working` or `MockScenario::HighContext` and update them to expect `sub 1/2 (2)` / `sub 2/3 (4)` (while adding explicit tests for `mode: "active_total"` and `stale == 0`!).

## Risks / Trade-offs

- **Existing unit/integration tests asserting default `SubagentsWidget` output on `MockScenario::Working` (`sub 1/2`)** -> Explicitly audited and updated in Task 2.2 so both `active_total_stale` (`sub 1/2 (2)`) and legacy `active_total` (`sub 1/2`) are covered.
- **Duplicate `is_subagent_active` in `agent.rs`** -> Remove the private duplicate in `src/widgets/catalog/agent.rs` and import `crate::ingest::is_subagent_active` so `ActivityWidget` and `SubagentsWidget` stay 100% consistent with ingestion.
