# ingest-git-and-pipeline Specification

## Purpose

Defines the timeout-bounded, lock-safe Git collectors (`C1` core status & diff stats, `C2` worktree metadata, `C3` origin/upstream remotes & fork links) and the unified demand-driven ingestion pipeline orchestrator integrating stdin decoding, disk TTL caching, local collectors, and v2 extensions.

## Requirements

### Requirement: Timeout-bounded lock-safe subprocess execution for Git
The Git collector layer SHALL execute `git` subprocesses with lock-avoidance and non-interactive settings (`--no-optional-locks`, `-c core.fsmonitor=false`, `-c gc.auto=0`, `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`, `LC_ALL=C`), drain `stdout`/`stderr` concurrently without pipe deadlocks, enforce a configurable wall-clock timeout (default 400 ms), and explicitly terminate timed-out child processes.

#### Scenario: Terminating a hung subprocess when timeout expires
- **WHEN** a subprocess exceeds the configured timeout budget
- **THEN** the runner kills and reaps the child process, returns a timeout error promptly without hanging, and never panics

### Requirement: Batched Git C1, C2, and C3 metadata collection
The Git collector layer SHALL collect core repository status (`C1`: root, branch or detached HEAD, SHA, upstream, ahead/behind, dirty/file/conflict/stash counts, and optional diff stats), worktree metadata (`C2`: linked flag, name, main path, count), and remote topology (`C3`: parsed `origin`/`upstream` endpoints, HTTPS `web_url`, and fork detection).

#### Scenario: Collecting C1 core status and diff stats on normal and unborn repositories
- **WHEN** `C1` runs in a repository with staged, unstaged, untracked, and committed changes (or an unborn repository before the first commit)
- **THEN** it accurately reports branch, short SHA (or `None` when unborn), dirty flag, per-category file counts, ahead/behind counts, and summed insertions/deletions when diff stats are demanded

#### Scenario: Detecting linked worktree metadata in C2
- **WHEN** `C2` runs inside a linked Git worktree attached to a main repository
- **THEN** it reports `is_linked_worktree: true`, the linked worktree's directory name, the main worktree path, and `worktree_count >= 2`

#### Scenario: Parsing origin and upstream remotes with fork detection in C3
- **WHEN** `C3` runs in a repository with both `origin` (`git@github.com:alice/repo.git`) and `upstream` (`https://github.com/org/repo.git`) remotes
- **THEN** both endpoints populate `host`, `owner`, `repo`, and `https://...` `web_url` fields and `is_fork` is `true`

### Requirement: Unified demand-driven ingestion pipeline with TTL and negative caching
The top-level ingestion pipeline (`ingest_from_bytes` / `ingest_payload`) SHALL decode `stdin`, compute active `DataDemand` for the requested `RenderTarget` merged with any extra demand, skip every undemanded or non-Git-gated collector, serve fresh cached Git results from `DiskCache` without spawning `git`, write negative cache entries on Git failures or timeouts, run cold independent collectors concurrently, and invoke matching registered v2 `Collector` extensions.

#### Scenario: Warm disk cache serves Git C1–C3 without spawning git
- **WHEN** a repository's Git metadata has been cached within its TTL and `ingest_from_bytes` runs again with an invalid/nonexistent `git_program` override
- **THEN** the pipeline returns the cached `GitInfo` directly from disk without spawning `git`

#### Scenario: Negative cache suppresses repeated failing or timed-out Git spawns
- **WHEN** a Git collector fails or times out on the first invocation and writes a negative cache entry
- **THEN** a subsequent invocation within `negative_ttl_ms` returns `git: None` immediately without spawning `git`

#### Scenario: Title render target and non-Git VCS hints skip Git collectors
- **WHEN** `ingest_from_bytes` runs in `RenderTarget::Title` without Git widgets in `title.widgets`, or with a payload declaring `vcs.type` as `"jj"` or `"hg"`
- **THEN** `ctx.git` is `None` and no `git` subprocess is spawned

#### Scenario: Registered v2 custom collector populates RenderContext extensions
- **WHEN** a caller registers a `Collector` implementation and includes its ID in `extra_demand.custom_collectors`
- **THEN** the pipeline invokes the collector with `CollectorInput` (including resolved `git_repo_root` when available) and stores its value in `RenderContext::extensions`
