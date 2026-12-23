# subagents-rolling-tracker Specification

## Purpose

Defines the demand-driven, per-session disk-cached rolling subagent tracker (`subagents_tracker`) in `src/ingest/` that holds the current batch total while any subagent is active and folds the batch total into cumulative `stale` when active subagents drop to zero, with deterministic stateless fallback and read-only cache safety.

## Requirements

### Requirement: Demand-driven per-session subagents tracker in ingestion
The ingestion layer SHALL declare a `subagents_tracker` demand flag whenever the active render target includes a `subagents` widget, and SHALL load and update a per-session tracker record in `DiskCache` scoped by `conversation_id` (falling back to `session_id`) with a 24-hour rolling TTL, while honoring `read_only_cache` so preview and diagnostic runs never mutate disk state.

#### Scenario: Updating disk-cached rolling totals across a multi-batch session
- **WHEN** sequential statusline invocations share a `conversation_id` and report 2 active subagents (`sub-1`, `sub-2`), then 1 active (`sub-1`), then 2 active (`sub-1`, `sub-3`), then 0 active, and finally 1 active (`sub-4`)
- **THEN** `RenderContext.subagents_tracker` reports `(active=2, total=2, stale=0)`, `(active=1, total=2, stale=0)`, `(active=2, total=3, stale=0)`, `(active=0, total=0, stale=3)`, and `(active=1, total=1, stale=3)` respectively while persisting the updated tracker atomically to `DiskCache`

#### Scenario: Respecting read_only_cache and absent session identifiers
- **WHEN** ingestion runs with `read_only_cache == true` or against a payload omitting both `conversation_id` and `session_id`
- **THEN** no cache file is created or modified on disk, and absent session identifiers fall back deterministically to single-payload counts (`active`, `total = payload.subagents.len()`, `stale = 0`)

#### Scenario: Recovering cleanly from expired, corrupt, or clock-skewed cache entries
- **WHEN** the cached `subagents_tracker` file is missing, older than 24 hours, corrupt JSON, or written in the future relative to `now_epoch_ms`
- **THEN** ingestion treats the entry as a cache miss, initializes fresh counts from the current payload without panicking, and writes a valid envelope when writable

### Requirement: Stateless batch-folding state transition contract
When updating `subagents_tracker` state from a payload, the tracker SHALL count active subagents (entries whose state is not `IDLE`, `DONE`, `COMPLETED`, `STOPPED`, or `FINISHED`), retain unique seen batch identifiers and hold `batch_total = max(batch_total, batch_ids.len(), payload.subagents.len())` while `active > 0`, and fold `batch_total` into `stale` while moving seen batch identifiers into `archived_ids`, resetting `batch_total` to `0`, and clearing `batch_ids` when `active == 0`.

#### Scenario: Counting subagents without explicit IDs via high-water fallback
- **WHEN** a payload reports subagent entries whose `id` fields are absent while `active > 0`
- **THEN** `batch_total` tracks at least `max(batch_total, payload.subagents.len())` until `active` drops to `0`, at which point `batch_total` folds into `stale`

#### Scenario: Handling repeated zero-active invocations and lingering inactive entries idempotently
- **WHEN** `active == 0` is observed across multiple consecutive invocations with either an empty `subagents` array or lingering `IDLE`/`DONE` entries whose IDs were already archived
- **THEN** `stale` remains unchanged and `batch_total` stays `0` without double-counting completed subagents

### Requirement: Wave 1 three-phase atomic decomposition
Wave 1 SHALL decompose implementation into three sequential, independently verifiable Tier 3 phase handoffs carrying the full parent wave prefix: `epic-3-ux-and-agents-wave-1-phase-1-subagents-session-tracker`, `epic-3-ux-and-agents-wave-1-phase-2-subagents-widget-and-mocks`, and `epic-3-ux-and-agents-wave-1-phase-3-inspector-three-state-icon`.

#### Scenario: Verifying Wave 1 phase handoff scaffolding
- **WHEN** Wave 1 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase changes exist under `openspec/changes/` with concrete file and verification scopes linked back to `epic-3-ux-and-agents-wave-1-agents-and-icon-fixes`
