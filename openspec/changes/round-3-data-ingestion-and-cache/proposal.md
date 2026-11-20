# Proposal

## Why

Antigravity CLI pipes a rich live session JSON payload to `stdin` on every state change (throttled to 300ms, 5s timeout), while a small set of high-value signals—session start time (`B1`) and Git repository state (`C1`–`C3`)—require fast local I/O or subprocess calls. Separating data ingestion, selective collection, and disk TTL caching keeps piped rendering snappy and isolates future v2 collectors cleanly.

## What Changes

- **Round 3 Investigation Scope (Element 3 — Data Ingestion, Collectors & Cache):**
  - Design the **Antigravity Stdin Payload Adapter** covering all documented `agy` JSON fields (`cwd`, `session_id`, `conversation_id`, `conversation_title`, `transcript_path`, `model`, `workspace`, `version`, `context_window`, `exceeds_200k_tokens`, `agent`, `product`, `quota`, `agent_state`, `vcs`, `cycle_mode`, `sandbox`, `subagents`, `artifact_count`, `plan_tier`, `email`, `pending_input_count`, `tool_confirmation_pending`, `task_count`, `terminal_width`, `vim`, `cost`), tolerant of missing/null/new fields.
  - Design **Line-1 Transcript Peek (`B1`)**: read only the first JSONL line of `transcript_path` to extract `created_at` for Session Clock without scanning the whole transcript file.
  - Design **Git Collectors (`C1`–`C3`)**:
    - Gated by `stdin.vcs.type == "git"` (with safe filesystem fallback if `vcs` is absent) and lazy-invoked only when active widgets actually request Git data.
    - Collects branch, dirty/clean, staged/unstaged/untracked counts, insertions/deletions, ahead/behind, conflicts, short SHA, root dir (`C1`), worktree metadata (`C2`), and origin/upstream owner/repo + fork detection (`C3`).
    - Strictly scoped to Git (Jujutsu `C5` and Mercurial `C6` are explicitly out of scope).
  - Design **System Metric Collector (`D5`)**: lightweight local memory usage readout, invoked only when configured.
  - Design the **Disk TTL Cache Layer**: atomic temp-file writes, per-repo/per-cwd cache keying, strict subprocess timeouts, negative caching on failures/timeouts, and cross-platform safety.
  - Define **v2 Collector Extension Interfaces** so future full-transcript streaming (`B2`, `B3`, `B4a`, `B5`), detached background Git PR/CI fetchers (`C4`), and cached Custom Commands (`D4`) plug in without reshaping the core render context.
- **Handoff Output:** This investigation change will decompose its work into atomic implementation OpenSpec changes named `round-3-phase-<number>-<phase-title>`.

## Capabilities

### New Capabilities
- `data-ingestion-and-cache`: Antigravity `stdin` payload normalization, demand-driven local collectors (line-1 transcript peek, Git `C1`–`C3`, system memory `D5`), atomic TTL caching, and v2 collector extension points.

### Modified Capabilities

## Impact

- Parent architecture reference: `openspec/changes/agy-statusline-architecture/`.
- Depends on: Round 1 (runtime/subprocess/filesystem primitives).
- Consumed by: Rounds 5 (Widget System) and 7 (CLI Entrypoint).
- **Open Questions to Investigate:**
  1. How can Git status/diff/worktree/remote queries be batched into the fewest possible `git` subprocess calls (e.g., `git status --porcelain=v2 --branch`)?
  2. What cache directory (`~/.cache/agy-statusline/` / XDG) and TTL defaults keep Git data fresh while staying well under the 300ms repaint cadence?
  3. How should `B1` handle missing/not-yet-created `transcript_path` files before the first turn is flushed?
  4. What exact demand-driven dependency declaration lets the ingestion layer skip collectors that no configured widget needs?
