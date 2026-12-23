# Tasks

## 1. Wave 1 Phase Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 3 phase handoffs (`epic-3-ux-and-agents-wave-1-phase-1-subagents-session-tracker`, `epic-3-ux-and-agents-wave-1-phase-2-subagents-widget-and-mocks`, and `epic-3-ux-and-agents-wave-1-phase-3-inspector-three-state-icon`) via `openspec new change` and verify all three appear in `openspec list`.

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Execute `epic-3-ux-and-agents-wave-1-phase-1-subagents-session-tracker` via `apply-wave` (demand flag, `CachePolicy` 24h TTL, `SubagentsTrackerState` & `SubagentsTrackerSnapshot` with `batch_ids`/`archived_ids` deduplication, `DiskCache` persistence honoring `read_only_cache`, and ingestion tests) and verify `cargo test --test ingest_payload_and_demand --test ingest_cache_transcript_memory --test ingest_git_and_pipeline` and `cargo test --lib ingest` pass.
- [x] 2.2 Execute `epic-3-ux-and-agents-wave-1-phase-2-subagents-widget-and-mocks` via `apply-wave` (`SubagentsWidget` default `active_total_stale` mode with `SpanRole::Paren` `(stale)` suffix, zero-stale omission, `0/0 (stale)` archived display, `hide_when` semantics, and `MockScenario` / fixture updates) and verify `cargo test --test widgets_agent_session_env --test widgets_git_layout_and_catalog` and `cargo test --lib widgets` pass.
- [x] 2.3 Execute `epic-3-ux-and-agents-wave-1-phase-3-inspector-three-state-icon` via `apply-wave` (`InspectorRow::OptionGlyph` 3-state `Default` / `None` / `Custom` handling for `"icon"`, `Default (<glyph>)` label display, undo/redo and save/reload round-trip tests) and verify `cargo test --test tui_gallery_inspector_and_interaction --test tui_e2e_workbench` and `cargo test --lib tui::inspector` pass.

## Workflow follow-up

- Execute each Tier 3 phase handoff (`epic-3-ux-and-agents-wave-1-phase-1..3-*`) sequentially via `apply-wave`.
- Once all Wave 1 phases finish (`2.1` through `2.3` checked), validate `epic-3-ux-and-agents-wave-1-agents-and-icon-fixes` strictly, sync specs, archive the wave, and run `decisions.py sync --change epic-3-ux-and-agents-wave-1-agents-and-icon-fixes`.
