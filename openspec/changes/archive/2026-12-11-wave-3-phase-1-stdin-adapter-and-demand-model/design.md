# Design

## Context

See `proposal.md` and parent design `openspec/changes/wave-3-data-ingestion-and-cache/design.md`.

Phase 1 lays down the pure-Rust data model, tolerant `stdin` JSON decoder, `RenderContext`, v2 `Collector` trait, and `DataDemand`/VCS gating logic in `src/ingest/` with zero new crate dependencies (using existing `serde` + `serde_json`) and zero `unsafe` code (`unsafe_code = "deny"`).

## Goals / Non-Goals

**Goals:**
- Define strongly-typed, forward-compatible `StdinPayload` structs matching every field in `tests/fixtures/payloads/` with `#[serde(default)]`, null-safe defaults, and `#[serde(flatten)] extra: BTreeMap<String, Value>`.
- Define `RenderContext`, `TranscriptStart`, `GitInfo` (`GitCoreInfo`, `GitWorktreeInfo`, `GitRemoteInfo`, `GitRemoteEndpoint`), `MemoryInfo`, and v2 `Collector` / `CollectorInput` traits so Phases 2–3 and Wave 5 build against stable types.
- Implement `DataDemand::from_config(&Config, RenderTarget)`, `DataDemand::merge`, and `VcsEligibility` / `detect_git_eligibility` with safe `.git` ancestor walking.

**Non-Goals:**
- Reading `transcript.jsonl`, reading host RAM, writing disk cache files, or spawning `git` subprocesses (implemented in Phases 2 and 3).

## Decisions

### Decision 1: Null-Tolerant Serde Deserialization Helpers (`src/ingest/payload.rs`)
- **Choice:** Use a small `deserialize_null_default<'de, D, T: Default + Deserialize<'de>>` helper on collection fields (`subagents: Vec<SubagentPayload>`, `quota: BTreeMap<String, QuotaBucketPayload>`) and `Option<T>` with `#[serde(default)]` on scalar/nested object fields.
- Validate that the top-level JSON value is an object before deserializing into `StdinPayload`; empty/whitespace input yields `PayloadDecodeStatus::EmptyInput` and non-object or invalid JSON yields `PayloadDecodeStatus::Malformed { message }`, always paired with `StdinPayload::default()`.
- Provide `StdinPayload::effective_cwd(&self) -> Option<&str>` preferring non-blank `workspace.current_dir`, then `cwd`, then `workspace.project_dir`.
- **Rationale:** Guarantees explicit JSON `null` values in partial or future `agy` payloads never trigger deserialization failures.

### Decision 2: Complete Domain Snapshot Types & v2 `Collector` Trait (`src/ingest/context.rs`)
- **Choice:** Define all Wave 3 snapshot types (`TranscriptStart`, `GitCoreInfo`, `GitWorktreeInfo`, `GitRemoteEndpoint`, `GitRemoteInfo`, `GitInfo`, `MemoryInfo`, `RenderContext`) plus `CollectorInput<'a>` and `pub trait Collector: Send + Sync` in Phase 1.
- Derive `Serialize` + `Deserialize` on `GitCoreInfo`, `GitWorktreeInfo`, `GitRemoteInfo`, `GitRemoteEndpoint`, and `MemoryInfo` so Phase 2/3 can serialize them directly into the disk TTL cache without wrapper boilerplate.
- **Rationale:** Locking the shared data types in Phase 1 allows Phases 2 and 3 to plug in cleanly without refactoring downstream signatures.

### Decision 3: `DataDemand` & VCS Eligibility (`src/ingest/demand.rs`)
- **Choice:** Inspect `config.lines` for `RenderTarget::StatusLine` and `config.title.widgets` for `RenderTarget::Title` using `crate::config::widget_ids`.
- For `widget_ids::GIT_STATUS`, set `git_core = true` and set `git_diff_stats = true` unless the widget instance explicitly sets `options["show_diff_stats"] == false` or `options["diff_stats"] == false`.
- Expose `DataDemand::needs_any_git(&self) -> bool` and `DataDemand::is_empty(&self) -> bool`.
- Implement `check_git_eligibility(payload: &StdinPayload) -> GitEligibility`:
  - `vcs.type == Some("git")` (case-insensitive trimmed match) -> `GitEligibility::ExplicitGit`
  - `vcs.type == Some(other)` (non-empty) -> `GitEligibility::ExplicitNonGit(other)`
  - Otherwise -> walk `Path::ancestors()` from `effective_cwd()` checking `ancestor.join(".git").exists()` (handles both `.git/` directories and linked worktree `.git` files) -> `GitEligibility::DetectedGitRoot(root)` or `GitEligibility::NotGit`.
- **Rationale:** Pure filesystem metadata checks take microseconds and avoid spawning `git` in non-Git or Jujutsu/Mercurial repos.

## Risks / Trade-offs

- **Numeric type drift in Antigravity payloads (e.g. `remaining_amount` integer vs float)** -> Mitigated by typing `remaining_amount: Option<f64>` and `total_usd`/`subagent_usd`: `Option<f64>` so both integer and floating-point JSON numbers decode cleanly.
- **Workspace paths in fixtures not existing on disk during unit tests** -> Mitigated by having `check_git_eligibility` return `ExplicitGit` immediately when `vcs.type == "git"` without touching the filesystem, and testing `.git` fallback using temp directories.
