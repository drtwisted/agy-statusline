# Tasks

## 1. Timeout-Bounded Subprocess Runner and Git Collectors (C1–C3)

- [x] 1.1 Implement `src/ingest/git.rs` with `DEFAULT_GIT_TIMEOUT_MS`, `CommandOutput`, `CommandError`, deadlock-free `run_command_with_timeout` (concurrent capped stdout/stderr reader threads + `kill()`/`wait()` on timeout), lock-safe `git` invocation flags (`--no-optional-locks`, `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`, `LC_ALL=C`), pure parsers (`parse_rev_parse`, `parse_status_porcelain_v2`, `parse_diff_shortstat`, `parse_worktree_list_porcelain`, `parse_remote_config`, `parse_remote_url`), and collectors (`collect_git_core`, `collect_git_worktree`, `collect_git_remote` plus `*_with_program` variants), verified via `cargo test --lib ingest::git`

## 2. Unified Demand-Driven Ingestion Pipeline Orchestrator

- [x] 2.1 Implement `IngestOptions`, `ingest_from_bytes`, and `ingest_payload` in `src/ingest/mod.rs` (re-exporting public `git` APIs) integrating stdin decoding, `DataDemand` + `extra_demand`, `check_git_eligibility`, `DiskCache` positive/negative lookup & writeback, concurrent cold collection via `std::thread::scope`, `B1` transcript peek, `D5` memory collection, and v2 `Collector` extension execution, verified via `cargo test --lib ingest`

## 3. Real-Git and End-to-End Pipeline Integration Tests

- [x] 3.1 Add `tests/ingest_git_and_pipeline.rs` exercising real temporary Git repositories (unborn repo, staged/unstaged/untracked/conflict/ahead-behind/diff-stats, linked worktree `C2`, origin+upstream SSH/HTTPS fork detection `C3`, local repo with no remotes, warm-cache zero-subprocess hit, negative cache on failing/timed-out command, `--title` mode skipping Git & memory, non-Git `jj`/`hg` gating, `B1` + `D5` demand execution, and registered v2 `Collector` extensions); verify all workspace gates pass (`cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `openspec validate wave-3-phase-3-git-collectors-and-pipeline --strict`)
