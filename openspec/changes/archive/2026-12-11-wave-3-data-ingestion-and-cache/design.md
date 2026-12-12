# Design

## Context

See `proposal.md` for motivation and parent architecture context in `openspec/changes/agy-statusline-architecture/`.

Waves 1 and 2 established the single-crate Rust architecture (`edition = "2024"`, MSRV `1.85.0`, `unsafe_code = "deny"`, pure-Rust static Linux musl target), canonical `tests/fixtures/payloads/` and `tests/fixtures/transcripts/` fixtures, the `<20ms` p95 warm-cache piped cold-start latency budget, and `src/config/schema.rs` exporting canonical `widget_ids` (`session_clock`, `git_status`, `git_worktree`, `git_remote`, `memory`, etc.).

Antigravity CLI invokes `agy-statusline` on every state change (throttled to 300ms, hard-killed at 5s, circuit-breaker tripped after 30 consecutive non-zero exits). `src/ingest/` sits at the front of the runtime rendering pipeline: it normalizes `stdin` JSON into a strongly-typed `RenderContext`, computes exact collector demand for the active render mode (`statusLine` vs. `--title`), and executes only the required local/Git collectors backed by a fast atomic disk TTL cache.

## Goals / Non-Goals

**Goals:**
- Provide a 100% panic-free, forward-compatible Antigravity `StdinPayload` decoder covering every documented field in `tests/fixtures/payloads/` while tolerating missing, `null`, or unrecognized fields.
- Compute demand-driven collector execution plans (`DataDemand`) scoped to the active render target (`statusLine` vs. `--title`) and gated by `stdin.vcs.type` (with safe `.git` ancestor fallback when `vcs` is absent).
- Implement O(1) `B1` line-1 transcript peeking (64 KiB safety cap, pure-Rust RFC 3339 parser, non-negative-cached `Pending` state before turn 1 flushes).
- Implement lock-safe, timeout-bounded Git `C1`–`C3` collectors (`--no-optional-locks`, parallel sub-queries, remote URL/fork parsing) and cross-platform `D5` memory collection without slow shell wrappers.
- Provide a cross-platform atomic disk TTL cache (temp file + rename, negative caching on failures/timeouts, transparent corruption recovery).
- Expose a clean v2 `Collector` trait and `extensions: BTreeMap<String, Value>` bag on `RenderContext` for future `B2`–`B5`, `C4`, and `D4` collectors.
- Decompose Wave 3 into 3 atomic Phase Implementation OpenSpec changes (`wave-3-phase-1-*` through `wave-3-phase-3-*`).

**Non-Goals:**
- Rendering widgets, formatting strings, or evaluating `E7` conditional hide predicates (Wave 5).
- Supporting Jujutsu (`C5`) or Mercurial (`C6`) VCS queries (explicitly dropped).
- Implementing full-transcript streaming (`B2`–`B5`), detached background PR/CI polling (`C4`), or arbitrary custom shell command execution (`D4`) in v1 — Wave 3 only defines the extension interfaces.
- Using C-linked native libraries such as `libgit2-sys` that complicate static musl cross-compilation.

## Decisions

### Decision 1: Tolerant `StdinPayload` Model, `RenderContext`, and v2 `Collector` Extension Trait
- **Choice:** Define `src/ingest/payload.rs` and `src/ingest/context.rs`:
  - `StdinPayload`: strongly-typed serde structs mirroring every documented Antigravity CLI field (`cwd`, `session_id`, `conversation_id`, `conversation_title`, `transcript_path`, `workspace`, `version`, `product`, `terminal_width`, `model`, `context_window`, `exceeds_200k_tokens`, `agent_state`, `agent`, `subagents`, `artifact_count`, `task_count`, `pending_input_count`, `tool_confirmation_pending`, `cycle_mode`, `sandbox`, `vim`, `email`, `plan_tier`, `quota: BTreeMap<String, QuotaBucket>`, `cost`, `vcs`) where every field defaults gracefully on omission or `null` and each struct carries `#[serde(flatten)] pub extra: BTreeMap<String, Value>`.
  - `decode_stdin_payload(raw: &[u8]) -> PayloadDecodeResult { payload: StdinPayload, status: PayloadDecodeStatus }` where `PayloadDecodeStatus` distinguishes `Valid`, `EmptyInput`, and `Malformed { message }` (never panics; empty/malformed returns default empty `StdinPayload` plus diagnostic).
  - `RenderContext`: bundles `payload: StdinPayload`, `payload_status: PayloadDecodeStatus`, `now_epoch_ms: u64`, `transcript_start: TranscriptStart`, `git: Option<GitInfo>` (`core: Option<GitCoreInfo>`, `worktree: Option<GitWorktreeInfo>`, `remote: Option<GitRemoteInfo>`), `memory: Option<MemoryInfo>`, and `extensions: BTreeMap<String, Value>`.
  - v2 extension trait: `pub trait Collector: Send + Sync { fn id(&self) -> &'static str; fn collect(&self, input: &CollectorInput<'_>) -> Option<Value>; }` invoked only when `demand.custom_collectors.contains(collector.id())`.
- **Rationale:** Matches Wave 2's lossless forward-compatibility pattern, cleanly separates raw `stdin` transport fields from locally collected enrichment data, and gives Waves 5–7 a single immutable snapshot per render pass.
- **Alternatives Considered:**
  - *Raw `serde_json::Value` passed to widgets:* Forces ad-hoc JSON traversal and repeated null checks across 20+ Wave 5 widgets.
  - *Strict serde decoding without defaults:* Breaks on minimal payloads (`minimal_omitted_fields.json`) or future `agy` CLI versions.

### Decision 2: Demand-Driven Planning (`DataDemand`) & VCS Gating
- **Choice:** Define `src/ingest/demand.rs`:
  ```text
  RenderTarget { StatusLine, Title }

  DataDemand {
    transcript_start: bool,
    git_core: bool,
    git_diff_stats: bool,
    git_worktree: bool,
    git_remote: bool,
    memory: bool,
    custom_collectors: BTreeSet<String>,
  }
  ```
  - `DataDemand::from_config(config: &Config, target: RenderTarget) -> DataDemand` inspects ONLY `config.lines` (for `StatusLine`) or `config.title.widgets` (for `Title`), mapping canonical `widget_ids` (`SESSION_CLOCK` -> `transcript_start`, `GIT_STATUS` -> `git_core` + `git_diff_stats` unless widget option disables diff stats, `GIT_WORKTREE` -> `git_worktree`, `GIT_REMOTE` -> `git_remote`, `MEMORY` -> `memory`).
  - `DataDemand::merge(&mut self, other: &DataDemand)` lets Wave 5's widget registry refine or add collector demand cleanly without creating a reverse dependency from Wave 3 to Wave 5.
  - **VCS Gating:**
    - `payload.vcs.type == Some("git")` -> eligible for Git collectors.
    - `payload.vcs.type == Some(other)` (`"jj"`, `"hg"`, etc.) -> unconditionally skip all Git collectors.
    - `payload.vcs.type == None` -> walk ancestors of effective `cwd` (`workspace.current_dir` -> `cwd` -> `workspace.project_dir`) checking `dir.join(".git").exists()` (pure stat calls, zero subprocesses); skip Git if none found.
- **Rationale:** Guarantees `--title` renders and non-Git directories pay zero subprocess cost and avoids spawning `git` inside Jujutsu/Mercurial repos.
- **Alternatives Considered:**
  - *Always running Git collectors on every piped render:* Wastes 10–40ms on non-Git layouts and violates the `<20ms` warm-cache budget.

### Decision 3: Cross-Platform Cache Path Resolution, Atomic Disk TTL Cache & Negative Caching
- **Choice:** Implement `src/ingest/cache.rs`:
  - **Cache directory precedence (pure `std::env`):**
    1. `AGY_STATUSLINE_CACHE_DIR` (if non-blank)
    2. `$XDG_CACHE_HOME/agy-statusline` (if non-blank)
    3. Platform fallback: `$HOME/.cache/agy-statusline` on Unix/macOS; `%LOCALAPPDATA%\agy-statusline\cache` (falling back to `std::env::temp_dir().join("agy-statusline-cache")`) on Windows.
  - **Deterministic keying:** 64-bit FNV-1a (or two-lane 128-bit) hex digest of `"{collector_id}\0{normalized_scope_key}"`, producing short collision-resistant filenames `<collector_id>-<hex>.json` safe across Windows/macOS/Linux path limits.
  - **Envelope format:** `{ "schemaVersion": 1, "writtenAtMs": <u64>, "ttlMs": <u64>, "kind": "ok" | "negative", "value": <T | null> }`.
  - **TTL Defaults (`CachePolicy`):**
    - Git `C1` (`git_core` + `git_diff_stats`): **2,000 ms**
    - Git `C2` (`git_worktree`) & `C3` (`git_remote`): **15,000 ms**
    - System memory `D5` (optional cache or direct `<1ms` query): direct query by default (sub-millisecond), with optional cache support for testing.
    - Negative cache (collector failure/timeout): **5,000 ms**
  - **Atomic writes without `fsync`:** Write JSON to a unique sibling temp file in the cache directory (`<key>.<pid>.<counter>.tmp`) and atomically `fs::rename` over the target path. Deliberately skip `sync_all()` because cache entries are ephemeral/rebuildable and macOS `F_FULLFSYNC` adds 5–15ms latency.
  - **Corruption tolerance:** Unreadable, truncated, wrong-version, or unparseable cache files are treated as cache misses and overwritten on the next successful refresh; cache I/O failures never fail the render.
- **Rationale:** Collapses bursty 300ms `agy` repaints into `<1ms` local JSON reads while keeping Git data fresh across file edits and preventing hung repos from stalling every repaint.
- **Alternatives Considered:**
  - *In-memory daemon cache:* Violates the single-binary stateless piped architecture.
  - *`fsync` on every cache write:* Risks breaching the `<20ms` cold-start budget on macOS APFS.

### Decision 4: `B1` Line-1 Transcript Peek (`session_clock`)
- **Choice:** Implement `src/ingest/transcript.rs`:
  - Open `transcript_path` with `BufReader`, read bytes up to the first `\n` capped at **64 KiB** (`Take`), never reading line 2+.
  - Parse line 1 JSON for `"created_at"` (string) and decode RFC 3339 UTC/offset timestamps (`YYYY-MM-DDTHH:MM:SS[.fff](Z|±HH:MM)`) via a small, thoroughly tested pure-Rust parser (~60 LOC, zero external datetime crates).
  - Return a typed `TranscriptStart` enum:
    - `Available { created_at_epoch_ms: u64, raw: String }`
    - `Pending` (path omitted, file not yet created, or 0-byte empty file before turn 1 flushes — NEVER negatively cached so the Session Clock appears immediately once turn 1 lands)
    - `Invalid { reason: String }` (line 1 exceeds 64 KiB cap, invalid UTF-8/JSON, or missing/unparseable `created_at`)
- **Rationale:** Guarantees O(1) constant-time execution regardless of multi-megabyte conversation transcripts and keeps binary dependencies lean.
- **Alternatives Considered:**
  - *Adding `chrono` or `time` crate:* Unnecessary compile-time and binary-size overhead solely for RFC 3339 parsing.
  - *Scanning line 2 when line 1 is malformed:* Risks linear scan on corrupted transcripts and violates the O(1) contract.

### Decision 5: System Memory Collector (`D5`) via Minimal `sysinfo`
- **Choice:** Add `sysinfo` with minimal features (`default-features = false, features = ["system"]`) for `src/ingest/memory.rs`:
  - Refresh only RAM metrics (`MemoryRefreshKind::nothing().with_ram()`)—never processes, CPUs, disks, or networks—keeping query latency `<1ms` across macOS, Linux (including musl), and Windows.
  - Expose `MemoryInfo { total_bytes: u64, used_bytes: u64, available_bytes: u64, used_percentage: f64 }` behind an injectable provider trait so unit tests run deterministically offline.
- **Rationale:** Compatible with `unsafe_code = "deny"` in our crate, eliminates slow 150–400ms Windows PowerShell/WMIC subprocess calls and fragile `vm_stat` locale parsing on macOS, and only executes when `demand.memory == true`.
- **Alternatives Considered:**
  - *OS-specific subprocesses (`vm_stat`/`sysctl` on macOS, PowerShell on Windows, `/proc/meminfo` on Linux):* Unacceptable cold-start latency on Windows and brittle text parsing across OS versions.

### Decision 6: Batched, Lock-Safe, Timeout-Bounded Git Collectors (`C1`–`C3`)
- **Choice:** Implement `src/ingest/git.rs` shelling out to `git` with `GIT_OPTIONAL_LOCKS=0` + `--no-optional-locks -c core.fsmonitor=false -c gc.auto=0`:
  - **Bounded subprocess runner (`run_command_with_timeout`):** Spawns `git` with piped `stdout`/`stderr` and null `stdin`, polls `try_wait()` with a short backoff (draining stdout/stderr on reader threads to avoid pipe deadlocks) up to `timeout` (default **400ms**), and calls `child.kill()` + `child.wait()` on timeout.
  - **Minimal batched command set (invoked only per `DataDemand` and run concurrently via `std::thread::scope` when multiple groups are demanded and cache-cold):**
    - **Core (`C1`):**
      1. `git rev-parse --show-toplevel --git-dir --git-common-dir` -> canonical `repo_root` (also serves as the cache scope key and detects linked worktrees for `C2`!).
      2. `git status --porcelain=v2 --branch --show-stash` -> branch name / detached HEAD state, full & 7-char short SHA, upstream name, ahead/behind counts, staged/unstaged/untracked/conflict (unmerged) counts, stash count, and `is_dirty`.
      3. When `demand.git_diff_stats == true`: `git diff --shortstat` (unstaged) + `git diff --cached --shortstat` (staged) -> summed `insertions` and `deletions` (works cleanly even on unborn repositories with no `HEAD` commit).
    - **Worktree (`C2`, only when `demand.git_worktree == true`):**
      - Combines `git-dir != git-common-dir` (from `rev-parse`) with `git worktree list --porcelain` -> `is_linked_worktree`, `worktree_name`, `main_worktree_path`, `worktree_count`.
    - **Remotes (`C3`, only when `demand.git_remote == true`):**
      - `git config --get-regexp ^remote\.(origin|upstream)\.url$` (with clean handling of exit code `1` = no matching remotes) -> parses SSH (`git@host:owner/repo.git`), `ssh://`, and `https://` URLs into `{ name, raw_url, host, owner, repo, web_url }`, setting `is_fork = true` when both `origin` and `upstream` exist with distinct `owner/repo`.
- **Rationale:** Minimizes subprocess spawns (2–3 fast commands for full `C1`, zero spawns for unrequested `C2`/`C3`), prevents lock contention with user `git` operations, guarantees bounded latency even in massive monorepos, and avoids `libgit2-sys` C cross-compilation issues.
- **Alternatives Considered:**
  - *`git diff HEAD --shortstat`:* Fails on initial unborn repos before the first commit; separate unstaged + cached `--shortstat` handles both unborn and normal repos uniformly.
  - *`git2` (`libgit2`) native binding:* Breaks static musl simplicity and bloats binary size.

### Decision 7: Atomic Phase Decomposition (Wave 3 -> Phases 1–3)
Decompose Wave 3 implementation into three sequential, cohesive, independently testable OpenSpec changes:
1. **`wave-3-phase-1-stdin-adapter-and-demand-model`** — Tolerant `StdinPayload` serde model & decoder (`src/ingest/payload.rs`), normalized `RenderContext` & v2 `Collector` trait (`src/ingest/context.rs`), demand planner `DataDemand` & `.git` VCS gating (`src/ingest/demand.rs`), plus unit/integration tests covering all 11 Wave 1 payload fixtures, minimal/malformed inputs, and demand gating.
2. **`wave-3-phase-2-disk-cache-transcript-and-memory`** — Cross-platform cache path resolver & atomic disk TTL cache with negative caching (`src/ingest/cache.rs`), `B1` line-1 transcript peek + pure-Rust RFC 3339 parser (`src/ingest/transcript.rs`), and `D5` cross-platform system memory collector via minimal `sysinfo` (`src/ingest/memory.rs`) + comprehensive offline unit/temp-dir tests.
3. **`wave-3-phase-3-git-collectors-and-pipeline`** — Lock-safe timeout-bounded subprocess runner and Git `C1`–`C3` collectors (`src/ingest/git.rs`) + top-level demand-driven `ingest_context` pipeline orchestrator (`src/ingest/mod.rs`) integrating payload decoding, demand gating, cache hits/misses/negative caching, concurrent collection, and v2 extensions + real temp-git-repo, worktree, remote-fork, timeout, and fixture-backed integration tests.

## Risks / Trade-offs

- **Windows/Unix pipe deadlock during `try_wait` timeout loop** -> Mitigated by reading child `stdout` and `stderr` concurrently on scoped/joined helper threads with an output byte cap before polling child exit, preventing full OS pipe buffers from blocking child termination.
- **Cold-cache Git latency in very large repositories** -> Mitigated by the 400ms per-command timeout, negative caching for 5s on timeout, `--no-optional-locks -c core.fsmonitor=false`, and 2s positive TTL so subsequent 300ms repaints hit disk cache in `<1ms`.
- **Adding `sysinfo` crate impact on compile time / binary size** -> Mitigated by enabling ONLY `default-features = false, features = ["system"]` and verifying release binary size and `<20ms` cold-start benchmark remain unaffected.
- **Subtle `git` path formatting on Windows (MSYS/backslash paths) or worktree `.git` files** -> Mitigated by using `git rev-parse --show-toplevel --git-dir --git-common-dir` (which resolves `.git` worktree pointer files natively) and normalizing paths before hashing cache keys.
