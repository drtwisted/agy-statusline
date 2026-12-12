# Proposal

## Why

Git repository state (`C1` core status & diff stats, `C2` worktree metadata, `C3` origin/upstream remotes & fork links) is the most expensive external signal in `agy-statusline`. Completing Wave 3 requires lock-safe, timeout-bounded batched Git collectors wired together with `stdin` decoding, `B1` transcript peeking, `D5` memory collection, disk TTL caching, and v2 collector extensions behind one unified ingestion pipeline entrypoint.

## What Changes

- Implement `src/ingest/git.rs`:
  - Timeout-bounded subprocess runner (`run_command_with_timeout`, default 400ms) using concurrent pipe reader threads (preventing OS pipe deadlocks) and explicit child `kill()` + `wait()` on timeout.
  - Lock-safe `git` invocation flags (`GIT_OPTIONAL_LOCKS=0`, `--no-optional-locks`, `-c core.fsmonitor=false`, `-c gc.auto=0`).
  - Pure parsers and batched collectors for:
    - `C1` Core Git (`git rev-parse --show-toplevel --git-dir --git-common-dir`, `git status --porcelain=v2 --branch --show-stash`, and conditional `git diff --shortstat` + `git diff --cached --shortstat` handling unborn repos).
    - `C2` Worktree metadata (`is_linked_worktree`, `worktree_name`, `main_worktree_path`, `worktree_count` via `git worktree list --porcelain`).
    - `C3` Remote metadata (`git config --get-regexp ^remote\.(origin|upstream)\.url$`, parsing SSH/`ssh://`/HTTPS URLs into host/owner/repo/HTTPS `web_url` and `is_fork` detection).
- Implement top-level demand-driven ingestion orchestrator in `src/ingest/mod.rs`:
  - `IngestOptions` (custom cache dir, `CachePolicy`, `git_timeout`, injectable `now_epoch_ms`, extra v2 `Collector` registry).
  - `ingest_from_bytes(&[u8], &Config, RenderTarget, &IngestOptions) -> RenderContext` (and `ingest_payload`) executing only demanded collectors, consulting disk TTL cache (positive + negative hits), running cold independent collectors concurrently via `std::thread::scope`, and invoking registered v2 `Collector` extensions.
- Add comprehensive integration tests (`tests/ingest_git_and_pipeline.rs`) exercising real temporary Git repositories (unborn repo, dirty/staged/untracked/conflict/ahead-behind/diff-stats, linked worktree, origin+upstream fork URLs, warm-cache zero-subprocess hit, negative cache on simulated timeout/failure, `--title` collector skipping, non-Git `jj`/`hg` gating, and v2 custom collector registration).

## Capabilities

### New Capabilities
- `ingest-git-and-pipeline`: Lock-safe timeout-bounded Git `C1`–`C3` collectors and the unified demand-driven ingestion pipeline orchestrator.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-3-data-ingestion-and-cache/`.
- Depends on: `wave-3-phase-1-stdin-adapter-and-demand-model`, `wave-3-phase-2-disk-cache-transcript-and-memory`.
- Consumed by: Wave 5 (Widget System), Wave 6 (Layout & Rendering Engine), and Wave 7 (CLI Entrypoint & `doctor`).
