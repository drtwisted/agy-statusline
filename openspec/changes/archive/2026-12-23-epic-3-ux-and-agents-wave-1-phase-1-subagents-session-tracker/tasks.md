# Tasks

## 1. Demand, Cache Policy, and Pure Subagents Tracker State Machine

- [x] 1.1 Add `pub subagents_tracker: bool` to `DataDemand` in `src/ingest/demand.rs` (set for `widget_ids::SUBAGENTS`, merged in `merge`, checked in `is_empty`) and `pub subagents_tracker_ttl_ms: u64` (`86_400_000`) to `CachePolicy` in `src/ingest/cache.rs`, updating any struct-literal test sites and verifying `cargo test --lib ingest::demand` and `cargo test --lib ingest::cache` pass.
- [x] 1.2 Create `src/ingest/subagents.rs` implementing `SubagentsTrackerSnapshot`, `SubagentsTrackerState`, `is_subagent_active(&SubagentPayload) -> bool`, and `advance_subagents_tracker` (handling active batch ID tracking, archived-ID filtering, zero-active folding into `stale`, ID-less high-water fallback, and repeated zero-active idempotence), attach `pub subagents_tracker: Option<SubagentsTrackerSnapshot>` to `RenderContext` in `src/ingest/context.rs`, re-export from `src/ingest/mod.rs`, and verify `cargo test --lib ingest::subagents` passes.

## 2. Pipeline Integration and Verification

- [x] 2.1 Wire `subagents_tracker` loading, advancement, and atomic `DiskCache` persistence (`"subagents_tracker"`, scope `conversation_id` -> `session_id`, honoring `IngestOptions::read_only_cache`, stateless fallback when both IDs are absent) into `ingest_payload` in `src/ingest/mod.rs`, and verify `cargo test --lib ingest` passes.
- [x] 2.2 Add integration tests in `tests/ingest_payload_and_demand.rs`, `tests/ingest_cache_transcript_memory.rs`, and `tests/ingest_git_and_pipeline.rs` covering multi-batch folding, mid-batch spawns, lingering `DONE`/`IDLE` entry idempotence, `read_only_cache`, no-session fallback, and corrupt/expired cache recovery, and verify `cargo test --test ingest_payload_and_demand --test ingest_cache_transcript_memory --test ingest_git_and_pipeline` and `cargo clippy --all-targets -- -D warnings` pass.

## Workflow follow-up

- Run independent Step 2 verification (`VERDICT: PASS`), sync `subagents-rolling-tracker` spec, archive `epic-3-ux-and-agents-wave-1-phase-1-subagents-session-tracker`, run `decisions.py sync`, and tick Task `2.1` in `epic-3-ux-and-agents-wave-1-agents-and-icon-fixes/tasks.md`.
