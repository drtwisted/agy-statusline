# data-ingestion-and-cache Specification

## Purpose

Defines the Antigravity CLI stdin payload adapter, demand-driven collector gating, line-1 transcript peek (`B1`), Git metadata collectors (`C1`–`C3`), system memory collection (`D5`), atomic disk TTL caching, and v2 collector extension interfaces for `agy-statusline`.

## Requirements

### Requirement: Tolerant Antigravity stdin JSON payload decoding
The ingestion layer SHALL decode Antigravity CLI `stdin` JSON payloads covering all documented session, workspace, model, context window, agent runtime, subagent, account, quota, cost, sandbox, Vim, and VCS fields, tolerating both string and structured-object `sandbox` shapes as well as omitted, `null`, and unrecognized future fields without failing or panicking.

#### Scenario: Decoding a complete Antigravity payload with unknown future fields
- **WHEN** a `stdin` JSON payload containing all documented fields plus unrecognized top-level and nested keys is decoded
- **THEN** all recognized fields populate the normalized payload structure accurately and unrecognized keys are preserved or safely ignored without error

#### Scenario: Decoding live Antigravity payload with sandbox object and vim mode
- **WHEN** a `stdin` JSON payload contains `"sandbox": {"enabled": false}` and `"vim": {"mode": "NORMAL"}` alongside session, model, context window, and quota fields
- **THEN** decoding succeeds with `Valid` status without falling back to an empty default payload

#### Scenario: Decoding minimal, empty, or malformed stdin input
- **WHEN** `stdin` contains a minimal JSON object with omitted optional fields, empty input, or syntactically invalid JSON
- **THEN** the adapter returns a safe normalized payload (or structured degraded diagnostic alongside an empty default payload) without panicking

### Requirement: Demand-driven collector planning and VCS gating
The ingestion layer SHALL compute a structured collection demand from the active render target (`statusLine` lines or `--title` strip) and SHALL skip every local collector that no active widget requires, skipping all Git collectors whenever `vcs.type` explicitly declares a non-Git VCS (`jj`, `hg`, or other non-`git` values).

#### Scenario: Title mode skips Git and memory collectors when absent from title strip
- **WHEN** the ingestion pipeline runs for `--title` mode whose title strip contains only `conversation_title` and `model` while `statusLine` lines include `git_status` and `memory`
- **THEN** neither Git subprocesses nor system memory collection are invoked

#### Scenario: Non-Git VCS hint suppresses Git collectors
- **WHEN** the active configuration includes `git_status` and the `stdin` payload specifies `vcs.type` as `"jj"` or `"hg"`
- **THEN** no `git` subprocess is spawned and Git data in the render context remains `None`

#### Scenario: Missing VCS field uses safe filesystem fallback
- **WHEN** `git_status` is requested and the `stdin` payload omits `vcs`
- **THEN** the ingestion layer checks parent directories for a `.git` file or directory before spawning `git` and skips Git collection when no repository root is found

### Requirement: O(1) line-1 transcript peek for Session Clock (B1)
When session start time is demanded, the ingestion layer SHALL read only the first JSONL line of `transcript_path` (bounded by a 64 KiB line cap) to parse its RFC 3339 `created_at` timestamp, handling absent, empty, or malformed files safely without scanning subsequent lines.

#### Scenario: Extracting session start timestamp from valid line 1
- **WHEN** `transcript_path` points to a JSONL file whose first line contains `"created_at": "2026-12-11T19:00:00Z"`
- **THEN** the collector returns an available session start timestamp matching that UTC instant without reading past line 1

#### Scenario: Pending transcript before first turn flushes
- **WHEN** `transcript_path` does not yet exist on disk or is empty
- **THEN** the collector reports a pending state without writing a negative cache entry so the timestamp resolves immediately on the next repaint after turn 1 is written

#### Scenario: Malformed line 1 degrades cleanly
- **WHEN** line 1 of `transcript_path` is invalid JSON or lacks a valid `created_at` timestamp even if line 2 contains a timestamp
- **THEN** the collector reports an invalid/unavailable state without scanning line 2 and without failing the render

### Requirement: Batched and timeout-bounded Git collectors (C1–C3)
When demanded inside a Git repository, the ingestion layer SHALL collect core status (`C1`: branch/detached HEAD, short SHA, dirty/clean, staged/unstaged/untracked/conflict counts, ahead/behind, root dir, optional diff insertions/deletions), worktree metadata (`C2`), and origin/upstream remote metadata with fork detection and browseable HTTPS links (`C3`) using lock-safe `git` invocations bounded by strict subprocess timeouts.

#### Scenario: Collecting core Git status without interfering with repository locks
- **WHEN** `git_status` is demanded inside a Git repository
- **THEN** the collector invokes `git` with lock-avoidance flags (`--no-optional-locks`) and a bounded timeout, returning parsed branch, short SHA, file counts, ahead/behind counts, and repository root

#### Scenario: Detecting linked worktrees and remote fork URLs
- **WHEN** `git_worktree` and `git_remote` are demanded in a linked worktree with `origin` and `upstream` remotes
- **THEN** the collectors identify the linked worktree name/count and extract normalized owner/repo pairs, HTTPS URLs, and fork status for `origin` and `upstream`

#### Scenario: Subprocess timeout terminates hung git process safely
- **WHEN** a `git` subprocess exceeds its configured timeout budget
- **THEN** the collector terminates the child process, records a short negative cache entry, and returns unavailable Git data without stalling past the render deadline

### Requirement: Demand-driven cross-platform system memory collector (D5)
When system memory usage is demanded, the ingestion layer SHALL collect total and used host memory in bytes using safe cross-platform OS queries without spawning slow shell wrappers, returning unavailable gracefully if memory metrics cannot be read.

#### Scenario: Collecting host memory when memory widget is active
- **WHEN** `memory` is present in the active render target
- **THEN** the collector returns non-zero total memory and bounded used memory bytes along with an accurate usage ratio

### Requirement: Cross-platform atomic disk TTL cache with negative caching
The ingestion layer SHALL resolve its cache directory via deterministic cross-platform precedence (`AGY_STATUSLINE_CACHE_DIR`, `$XDG_CACHE_HOME/agy-statusline`, platform default `~/.cache/agy-statusline` or `%LOCALAPPDATA%\agy-statusline\cache`), key entries deterministically by collector and target scope, serve fresh entries within their per-collector TTL, cache subprocess failures/timeouts briefly as negative entries, and persist updates via sibling temp-file atomic renames.

#### Scenario: Serving a warm-cache Git entry without spawning git
- **WHEN** a fresh cached `C1` entry exists within its TTL for the current repository
- **THEN** the ingestion pipeline returns the cached Git snapshot directly from disk without spawning any `git` subprocess

#### Scenario: Negative caching prevents repeated timeouts across rapid repaints
- **WHEN** a collector subprocess fails or times out and writes a short-TTL negative cache entry
- **THEN** subsequent invocations within the negative-cache TTL return unavailable immediately without re-spawning the failing subprocess

#### Scenario: Corrupt cache file recovers transparently
- **WHEN** an existing cache file on disk contains truncated or invalid JSON
- **THEN** the cache layer treats it as a cache miss without panicking and atomically replaces it on the next write

### Requirement: Extensible v2 collector interface
The ingestion layer SHALL expose a collector extension trait and opaque key-value extension map on the normalized render context so future v2 collectors (`B2`–`B5` transcript analytics, `C4` background PR/CI, and `D4` cached custom commands) can integrate without breaking the v1 `RenderContext` contract.

#### Scenario: Registering a custom collector extension
- **WHEN** a caller registers an additional collector implementing the v2 collector trait and requests its collector ID in `DataDemand`
- **THEN** the ingestion pipeline executes the collector (when demanded) and attaches its structured output to the render context extension map

### Requirement: Wave 3 atomic phase handoff decomposition
The Wave 3 investigation SHALL decompose its implementation into three atomic OpenSpec phase changes named `wave-3-phase-<number>-<phase-title>` covering the stdin adapter and demand model, disk TTL cache with local transcript/memory collectors, and Git `C1`–`C3` collectors with the full ingestion pipeline.

#### Scenario: Reviewing scaffolded Wave 3 phase changes
- **WHEN** a developer inspects active OpenSpec changes after Wave 3 investigation completes
- **THEN** `wave-3-phase-1-stdin-adapter-and-demand-model`, `wave-3-phase-2-disk-cache-transcript-and-memory`, and `wave-3-phase-3-git-collectors-and-pipeline` exist as proposal-only handoff changes linked to `wave-3-data-ingestion-and-cache`
