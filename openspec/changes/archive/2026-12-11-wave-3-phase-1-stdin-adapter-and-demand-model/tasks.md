# Tasks

## 1. Stdin Payload Adapter

- [x] 1.1 Implement `src/ingest/payload.rs` with forward-compatible `StdinPayload` and nested structs (`WorkspacePayload`, `ModelPayload`, `ContextWindowPayload`, `CurrentUsagePayload`, `AgentPayload`, `SubagentPayload`, `VimPayload`, `QuotaBucketPayload`, `CostPayload`, `VcsPayload`), null-tolerant deserialization helpers, `PayloadDecodeStatus`, `PayloadDecodeResult`, `decode_stdin_payload`, and `effective_cwd`, with unit tests verifying null/omitted/malformed inputs and `cargo test --lib ingest::payload` passing

## 2. Normalized RenderContext and v2 Collector Interface

- [x] 2.1 Implement `src/ingest/context.rs` defining `RenderContext`, `TranscriptStart`, `GitInfo`, `GitCoreInfo`, `GitWorktreeInfo`, `GitRemoteInfo`, `GitRemoteEndpoint`, `MemoryInfo`, `CollectorInput`, and the `Collector` trait, with unit tests verifying serde round-trips of cacheable structs and extension map helpers via `cargo test --lib ingest::context`

## 3. Demand Planner and VCS Eligibility Gating

- [x] 3.1 Implement `src/ingest/demand.rs` with `RenderTarget`, `DataDemand` (`from_config`, `merge`, `needs_any_git`, `is_empty`), `GitEligibility`, and `check_git_eligibility` (including `.git` directory and worktree `.git` file ancestor probing), and re-export all public Phase 1 types from `src/ingest/mod.rs`, verified via `cargo test --lib ingest::demand`

## 4. Fixture-Backed Integration Verification

- [x] 4.1 Add `tests/ingest_payload_and_demand.rs` verifying decoding across all 11 canonical `tests/fixtures/payloads/*.json` files (including unknown forward-compatible field preservation), minimal/empty/malformed inputs, `StatusLine` vs `Title` demand scoping, `show_diff_stats: false` opt-out, and explicit vs fallback `.git` gating; verify full workspace gates pass (`cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `openspec validate wave-3-phase-1-stdin-adapter-and-demand-model --strict`)
