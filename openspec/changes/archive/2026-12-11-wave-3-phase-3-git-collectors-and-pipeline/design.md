# Design

## Context

See `proposal.md` and parent design `openspec/changes/wave-3-data-ingestion-and-cache/design.md`.

Phases 1 and 2 delivered `StdinPayload`, `RenderContext`, `DataDemand`, `GitEligibility`, `DiskCache` + `CachePolicy`, `peek_transcript_start` (`B1`), and `collect_memory_with` (`D5`). Phase 3 implements `src/ingest/git.rs` (`C1`–`C3` collectors + timeout-bounded subprocess runner) and wires the complete demand-driven ingestion pipeline in `src/ingest/mod.rs`.

## Goals / Non-Goals

**Goals:**
- Implement a deadlock-free, timeout-bounded subprocess runner (`run_command_with_timeout`, default 400 ms) that kills and reaps timed-out children.
- Implement pure, unit-testable Git parsers and lock-safe `C1`, `C2`, and `C3` collectors (`--no-optional-locks`, `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`, `LC_ALL=C`).
- Implement `IngestOptions`, `ingest_from_bytes`, and `ingest_payload` in `src/ingest/mod.rs` combining payload decoding, demand planning, VCS gating, `DiskCache` positive/negative caching, concurrent cold collection (`std::thread::scope`), `B1`, `D5`, and v2 `Collector` extensions.
- Verify everything against real temporary Git repositories (normal, unborn, dirty/conflict/ahead-behind/diff-stats, linked worktrees, SSH/HTTPS fork remotes, warm-cache zero-spawn hits, negative caching on timeout/failure, `--title` isolation, and v2 extensions).

**Non-Goals:**
- Rendering widgets or ANSI formatting (Waves 5–6).
- Wiring CLI flags/subcommands or top-level `catch_unwind` (Wave 7).

## Decisions

### Decision 1: Deadlock-Free Timeout-Bounded Subprocess Runner (`src/ingest/git.rs`)
- **Choice:** `run_command_with_timeout` spawns the child with `Stdio::null()` stdin and piped stdout/stderr, immediately spawns two reader threads draining stdout/stderr with a 512 KiB per-stream safety cap (`Read::take`), and polls `child.try_wait()` every 2ms until exit or `deadline`. On timeout, calls `child.kill()` + `child.wait()`, joins the reader threads (which return EOF once the child exits), and returns `Err(CommandError::TimedOut)`.
- Prepend `--no-optional-locks -c core.fsmonitor=false -c gc.auto=0` and inject `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`, `LC_ALL=C` on every `git` invocation.
- **Rationale:** Draining stdout/stderr concurrently prevents OS pipe buffer deadlocks (~64 KiB on Unix/Windows); `LC_ALL=C` guarantees English `git diff --shortstat` tokens; `GIT_TERMINAL_PROMPT=0` guarantees `git` never hangs waiting for interactive credentials.

### Decision 2: Pure Parsers & Minimal Batched `git` Queries (`C1`–`C3`)
- **Choice:**
  - `C1` (`collect_git_core`):
    1. `git rev-parse --show-toplevel --git-dir --git-common-dir` -> canonical `repo_root` + resolved `git_dir` / `git_common_dir` (relative paths resolved against `cwd` in Rust so it works on all Git versions).
    2. `git status --porcelain=v2 --branch --show-stash` -> branch, detached, full/7-char SHA (`(initial)` -> `None`), upstream, ahead/behind, staged/unstaged/untracked/conflict/stash counts, `is_dirty`.
    3. When `include_diff_stats == true`: `git diff --shortstat` + `git diff --cached --shortstat` -> summed `insertions` and `deletions` (handles unborn repositories cleanly without failing on missing `HEAD`).
  - `C2` (`collect_git_worktree`):
    - `git rev-parse --show-toplevel --git-dir --git-common-dir` (comparing resolved `git_dir != git_common_dir` for `is_linked_worktree` and extracting `worktree_name` from `repo_root` basename) + `git worktree list --porcelain` (first `worktree <path>` is `main_worktree_path`, total count is `worktree_count`).
  - `C3` (`collect_git_remote`):
    - `git config --get-regexp ^remote\.(origin|upstream)\.url$` (treating exit code `1` as zero configured remotes -> empty `GitRemoteInfo { origin: None, upstream: None, is_fork: false }` rather than an error!).
    - Parse SCP-style SSH (`git@host:owner/repo.git`), `ssh://[user@]host[:port]/owner/repo.git`, and `http(s)://host[:port]/owner/repo.git` (including nested GitLab groups like `group/sub/repo.git`), derive `web_url = https://<host>/<owner>/<repo>`, and set `is_fork = true` when both `origin` and `upstream` exist and refer to distinct normalized `(host, owner, repo)` (or distinct `raw_url` if unparseable).
- **Rationale:** Keeps every parser pure and fast to unit-test while minimizing subprocess spawns per cache miss.

### Decision 3: Unified Demand-Driven Pipeline & Cache Scoping (`src/ingest/mod.rs`)
- **Choice:** Expose `IngestOptions<'a>` with `Default`:
  - `cache_dir: Option<PathBuf>`
  - `cache_policy: CachePolicy`
  - `git_timeout: Duration` (default 400ms)
  - `now_epoch_ms: Option<u64>`
  - `extra_demand: DataDemand`
  - `collectors: Vec<&'a dyn Collector>`
  - `memory_provider: Option<&'a dyn MemoryProvider>`
  - `git_program: Option<String>` (default `"git"`, injectable for deterministic offline/timeout tests)
- `ingest_from_bytes` decodes `stdin` via `decode_stdin_payload` and delegates to `ingest_payload`:
  1. Compute `demand = DataDemand::from_config(config, target)` and merge `options.extra_demand`.
  2. Determine `git_cwd` from `check_git_eligibility(&payload)` + `payload.effective_cwd()`. Only proceed with Git collectors if `demand.needs_any_git()` and eligible and `effective_cwd` is present.
  3. Cache lookup per demanded Git collector using `DiskCache` keyed by `(collector_id, cache_scope_key)`:
     - `C1` key: `"git_core_diff"` when `demand.git_diff_stats` is true, else `"git_core"` (if `"git_core"` is demanded without diff stats and misses, also check `"git_core_diff"` hit as a fast-path bonus if desired, or keep clean independent keys).
     - `C2` key: `"git_worktree"`.
     - `C3` key: `"git_remote"`.
     - `Hit(v)` -> reuse directly (zero subprocesses); `NegativeHit` -> skip subprocess; `Miss` -> schedule cold execution.
  4. Run cold Git collectors (plus `B1` transcript peek when `demand.transcript_start` and `D5` memory when `demand.memory`) concurrently inside `std::thread::scope`.
  5. Persist cold Git collector outcomes back to `DiskCache`: `Ok(v)` -> `put_ok` with its TTL; `Err(_)` -> `put_negative` with `negative_ttl_ms`.
  6. Populate `ctx.git = Some(...)` if any of `core`/`worktree`/`remote` is `Some`.
  7. Run any registered v2 `Collector` in `options.collectors` whose `id()` is in `demand.custom_collectors`, storing results in `ctx.extensions`.
- **Rationale:** Guarantees zero wasted spawns on warm cache, `--title` mode, non-Git repos, or negative-cached failures, while parallelizing cold Git queries to stay well below Antigravity's 300ms cadence.

## Risks / Trade-offs

- **Windows/macOS symlinked temp dirs (`/var` -> `/private/var` on macOS)**: Tests comparing `repo_root` or `main_worktree_path` against `temp_dir` paths must canonicalize paths (since `git rev-parse --show-toplevel` returns the realpath on macOS).
- **Empty repository remote list exit code 1**: `git config --get-regexp` exits with status `1` when no remotes match; handling exit code `1` as an empty `GitRemoteInfo` avoids falsely negative-caching local-only repos.
