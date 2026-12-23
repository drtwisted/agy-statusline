# Design

## Context

See `proposal.md` and parent wave design (`openspec/changes/epic-3-ux-and-agents-wave-1-agents-and-icon-fixes/design.md`). This phase implements the ingestion/cache half of GitHub Issue #1 so Phase 2 (`SubagentsWidget` and mocks) can consume `RenderContext.subagents_tracker` cleanly.

## Goals / Non-Goals

**Goals:**
- Demand-gate `subagents_tracker` strictly when the active `RenderTarget` includes `widget_ids::SUBAGENTS` (so configs without `subagents` perform zero extra disk I/O).
- Provide a pure, deterministic state transition `advance_subagents_tracker(prev: Option<SubagentsTrackerState>, payload: &[SubagentPayload]) -> (SubagentsTrackerState, SubagentsTrackerSnapshot)` with full ID-deduplicated batch/archive tracking and ID-less high-water fallback.
- Persist tracker state atomically in `DiskCache` under collector ID `"subagents_tracker"` with a 24h rolling TTL (`CachePolicy::subagents_tracker_ttl_ms = 86_400_000`), respecting `IngestOptions::read_only_cache`.

**Non-Goals:**
- Changing `SubagentsWidget::render`, `SubagentsWidget::demand`, or `MockScenario` (owned by Phase 2).
- Touching `src/tui/` (owned by Phase 3).

## Decisions

### 1. Pure `src/ingest/subagents.rs` module and state transition algorithm
- **Types:**
  - `SubagentsTrackerSnapshot { pub active: usize, pub total: usize, pub stale: usize }` (`#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]`)
  - `SubagentsTrackerState { pub batch_total: usize, pub batch_ids: BTreeSet<String>, pub archived_ids: BTreeSet<String>, pub stale: usize }` (`#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]`, `#[serde(default)]`)
- **Shared helper:** `pub fn is_subagent_active(sub: &SubagentPayload) -> bool` returning `true` when trimmed control-stripped `sub.state` is absent or not in `IDLE | DONE | COMPLETED | STOPPED | FINISHED` (case-insensitive), matching existing `src/widgets/catalog/agent.rs` behavior.
- **Pure transition `advance_subagents_tracker(prev: Option<SubagentsTrackerState>, payload: &[SubagentPayload]) -> (SubagentsTrackerState, SubagentsTrackerSnapshot)`:**
  1. Start from `let mut state = prev.unwrap_or_default()`.
  2. Count `active` across `payload` using `is_subagent_active`.
  3. Extract normalized non-blank `sub.id` values (trimmed, ASCII control chars stripped).
  4. **Branch A (`active > 0`):**
     - Partition current payload entries: any entry whose `id` is already in `state.archived_ids` AND is inactive (`!is_subagent_active`) belongs to a previously archived batch and MUST NOT inflate the new batch! Any active entry (or any new unseen entry not in `archived_ids`) belongs to the active batch: remove its `id` from `archived_ids` (if re-activated) and insert into `state.batch_ids`.
     - Let `batch_payload_count` be the number of payload entries not already archived-and-inactive.
     - Update `state.batch_total = state.batch_total.max(state.batch_ids.len()).max(batch_payload_count)`.
     - Snapshot = `SubagentsTrackerSnapshot { active, total: state.batch_total, stale: state.stale }`.
  5. **Branch B (`active == 0`):**
     - If `state.batch_total > 0`:
       - Fold any newly-seen inactive IDs not in `archived_ids` into `batch_ids` first so `batch_total = state.batch_total.max(state.batch_ids.len())`.
       - `state.stale = state.stale.saturating_add(state.batch_total)`.
       - Move all `state.batch_ids` into `state.archived_ids` and set `state.batch_total = 0`.
     - Else (`state.batch_total == 0`, no active batch was open):
       - Count any inactive payload entries whose non-blank `id` is NOT yet in `state.archived_ids` (or if an entry has no ID and `prev.is_none()`, count it once on initial observation). If any unseen completed entries are found, add their IDs to `state.archived_ids` and add that count to `state.stale`.
       - Repeated zero-active ticks with empty payloads or already-archived IDs leave `state.stale` unchanged (strictly idempotent).
     - Snapshot = `SubagentsTrackerSnapshot { active: 0, total: 0, stale: state.stale }`.
- **Stateless fallback (`conversation_id` and `session_id` both absent/blank):**
  - Do NOT read or write `DiskCache`. Compute `active = count(is_subagent_active)`, `total = payload.len()`, `stale = 0` directly from `payload` and attach `Some(SubagentsTrackerSnapshot { active, total, stale: 0 })`.

### 2. Scope key precedence and `read_only_cache` safety
- Scope key: trimmed non-blank `payload.conversation_id`, falling back to trimmed non-blank `payload.session_id`.
- Collector ID: `COLLECTOR_ID_SUBAGENTS_TRACKER = "subagents_tracker"`.
- When `demand.subagents_tracker` is `true` and a scope key exists:
  - Read via `cache.get::<SubagentsTrackerState>(COLLECTOR_ID_SUBAGENTS_TRACKER, scope_key, now_epoch_ms)`.
  - `CacheLookup::Hit(prev)` -> pass `Some(prev)`; `Miss` or `NegativeHit` -> pass `None`.
  - Compute `(next_state, snapshot)`.
  - Write via `cache.put_ok(COLLECTOR_ID_SUBAGENTS_TRACKER, scope_key, &next_state, now_epoch_ms, options.cache_policy.subagents_tracker_ttl_ms)` ONLY when `!options.read_only_cache`.
  - Store `ctx.subagents_tracker = Some(snapshot)`.

## Risks / Trade-offs

- **Existing tests constructing `CachePolicy { ... }` with struct literals** -> Check all `CachePolicy` construction sites (`src/ingest/cache.rs`, `tests/ingest_*.rs`) and ensure `..CachePolicy::default()` or explicit field updates keep compilation green.
- **Lingering `"DONE"` entries from an earlier batch remaining in `stdin.subagents` when a new batch starts** -> Handled cleanly in Branch A by ignoring entries that are both inactive and already in `state.archived_ids`.
