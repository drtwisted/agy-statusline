# Tasks

## 1. Wave 3 Phase Handoff Scaffolding

- [x] 1.1 Scaffold all 3 Wave 3 atomic Phase Implementation OpenSpec changes (`wave-3-phase-1-stdin-adapter-and-demand-model`, `wave-3-phase-2-disk-cache-transcript-and-memory`, `wave-3-phase-3-git-collectors-and-pipeline`) with proposal-only handoff `proposal.md` documents and verify all three appear in `openspec list --json`

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Plan, implement, verify, and archive `wave-3-phase-1-stdin-adapter-and-demand-model` (tolerant `StdinPayload` decoder, `RenderContext` & v2 `Collector` trait, `DataDemand` planner & `.git` VCS gating) and verify with `cargo test --all-targets` and `cargo clippy --all-targets -- -D warnings`
- [x] 2.2 Plan, implement, verify, and archive `wave-3-phase-2-disk-cache-transcript-and-memory` (cross-platform cache path & atomic disk TTL cache with negative caching, `B1` line-1 transcript peek + RFC 3339 parser, `D5` memory collector via minimal `sysinfo`) and verify with `cargo test --all-targets` and `cargo clippy --all-targets -- -D warnings`
- [ ] 2.3 Plan, implement, verify, and archive `wave-3-phase-3-git-collectors-and-pipeline` (timeout-bounded lock-safe Git `C1`–`C3` collectors, demand-driven `ingest_context` orchestrator, and real temp-git-repo + fixture-backed integration tests) and verify with `cargo test --all-targets`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate wave-3-data-ingestion-and-cache --strict`

## Workflow follow-up

- Execute Phases 1–3 sequentially via `executing-wave-phases` (`wave-3-phase-1-stdin-adapter-and-demand-model` -> `wave-3-phase-2-disk-cache-transcript-and-memory` -> `wave-3-phase-3-git-collectors-and-pipeline`).
- Once all 3 phase tasks above are checked off, sync `data-ingestion-and-cache` to main specs and archive `wave-3-data-ingestion-and-cache`.
