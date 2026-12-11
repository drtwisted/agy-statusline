# Proposal

## Why

Before local collectors or Git subprocesses can run, `agy-statusline` needs a panic-free, forward-compatible Antigravity `stdin` payload adapter, a normalized `RenderContext` with v2 collector extension hooks, and a demand-driven planner (`DataDemand`) that gates collectors by active render target (`statusLine` vs. `--title`) and VCS type.

## What Changes

- Implement `src/ingest/payload.rs`:
  - Strongly-typed `StdinPayload` and nested structs covering all documented Antigravity CLI JSON fields (`cwd`, `session_id`, `conversation_id`, `conversation_title`, `transcript_path`, `workspace`, `version`, `product`, `terminal_width`, `model`, `context_window`, `exceeds_200k_tokens`, `agent_state`, `agent`, `subagents`, `artifact_count`, `task_count`, `pending_input_count`, `tool_confirmation_pending`, `cycle_mode`, `sandbox`, `vim`, `email`, `plan_tier`, `quota`, `cost`, `vcs`) with `#[serde(default)]` and `#[serde(flatten)] extra: BTreeMap<String, Value>` for lossless forward compatibility.
  - Tolerant `decode_stdin_payload(&[u8]) -> PayloadDecodeResult` handling valid JSON, null/omitted fields, empty stdin, and malformed JSON without panicking.
- Implement `src/ingest/context.rs`:
  - Normalized `RenderContext`, `TranscriptStart`, `GitInfo` (`GitCoreInfo`, `GitWorktreeInfo`, `GitRemoteInfo`, `GitRemoteEndpoint`), `MemoryInfo`, and v2 `Collector` trait + `CollectorInput` + `extensions: BTreeMap<String, Value>` map.
- Implement `src/ingest/demand.rs`:
  - `RenderTarget` (`StatusLine`, `Title`), `DataDemand` (`transcript_start`, `git_core`, `git_diff_stats`, `git_worktree`, `git_remote`, `memory`, `custom_collectors`), `DataDemand::from_config(&Config, RenderTarget)`, `DataDemand::merge`, and VCS eligibility gating (`vcs.type == "git"`, skip non-`git`, safe `.git` ancestor probe when `vcs` is absent).
- Export public types from `src/ingest/mod.rs`.
- Add unit and integration tests (`tests/ingest_payload_and_demand.rs`) verifying decoding of all 11 Wave 1 canonical payload fixtures, minimal/malformed inputs, demand scoping (`statusLine` vs `--title`), and VCS gating.

## Capabilities

### New Capabilities
- `ingest-stdin-and-demand`: Tolerant Antigravity `stdin` JSON payload decoding, normalized `RenderContext` with v2 collector interfaces, and demand-driven collector gating.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-3-data-ingestion-and-cache/`.
- Depends on: Wave 1 (canonical payload fixtures), Wave 2 (`src/config/schema.rs` `Config` and `widget_ids`).
- Consumed by: `wave-3-phase-2-disk-cache-transcript-and-memory`, `wave-3-phase-3-git-collectors-and-pipeline`, Wave 5 (Widget System), and Wave 7 (CLI Entrypoint).
