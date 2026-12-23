# Proposal

## Why

`agy-statusline` runs statelessly on each statusline refresh, so tracking rolling `active, total, stale` subagent counts for GitHub [Issue #1](https://github.com/drtwisted/agy-statusline/issues/1) requires a per-session disk-cached state machine in the ingestion pipeline that preserves batch `total` until `active` reaches zero and then folds `total` into cumulative `stale` without double-counting completed subagents or mutating disk during read-only preview/doctor runs.

## What Changes

- **`src/ingest/demand.rs`**: Add `pub subagents_tracker: bool` to `DataDemand`, record it for `widget_ids::SUBAGENTS`, include it in `merge` and `is_empty`, and update demand unit tests.
- **`src/ingest/cache.rs`**: Add `pub subagents_tracker_ttl_ms: u64` (`86_400_000` — 24 hours) to `CachePolicy::default()`.
- **`src/ingest/context.rs`** (and new helper module `src/ingest/subagents.rs` or in `context.rs`):
  - Define `SubagentsTrackerSnapshot { active: usize, total: usize, stale: usize }` attached to `RenderContext.subagents_tracker: Option<SubagentsTrackerSnapshot>`.
  - Define serializable `SubagentsTrackerState { batch_total: usize, batch_ids: BTreeSet<String>, archived_ids: BTreeSet<String>, stale: usize }`, shared `is_subagent_active(&SubagentPayload) -> bool`, and pure state transition `advance(prev, payload) -> (SubagentsTrackerState, SubagentsTrackerSnapshot)`.
- **`src/ingest/mod.rs`**: When `demand.subagents_tracker` is true, resolve scope key `non_blank(conversation_id).or(non_blank(session_id))`; load previous state from `DiskCache` (`"subagents_tracker"`), compute `(next_state, snapshot)`, persist atomically when `!options.read_only_cache` and a scope key exists, and attach `ctx.subagents_tracker = Some(snapshot)`.
- **Tests (`src/ingest/*.rs`, `tests/ingest_payload_and_demand.rs`, `tests/ingest_cache_transcript_memory.rs`, `tests/ingest_git_and_pipeline.rs`)**: Cover multi-batch folding, mid-batch spawns, ID-less high-water fallback, repeated zero-active idempotence (including lingering `"DONE"` entries), absent session ID fallback, `read_only_cache`, and corrupt/expired cache recovery.

## Capabilities

### New Capabilities
- `subagents-rolling-tracker`: Demand-driven per-session `DiskCache` rolling subagent tracker and pure batch-folding state transition contract.

### Modified Capabilities

## Impact

- **Parent Wave:** `openspec/changes/epic-3-ux-and-agents-wave-1-agents-and-icon-fixes/`
- **Depends on:** None (first phase of Wave 1).
- **Downstream consumers:** `epic-3-ux-and-agents-wave-1-phase-2-subagents-widget-and-mocks` reads `RenderContext.subagents_tracker` inside `SubagentsWidget`.
