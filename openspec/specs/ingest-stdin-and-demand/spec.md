# ingest-stdin-and-demand Specification

## Purpose

Defines tolerant Antigravity CLI `stdin` JSON payload decoding, the normalized `RenderContext` data model with v2 collector extension hooks, and demand-driven collector gating (`DataDemand` and VCS eligibility checks) in `src/ingest/`.

## Requirements

### Requirement: Tolerant Antigravity stdin JSON payload decoding
The stdin adapter SHALL decode Antigravity CLI JSON payloads into strongly-typed structs covering all documented session, workspace, model, context window, agent runtime, subagent, account, quota, cost, sandbox, Vim, and VCS fields while preserving unrecognized top-level and nested keys and tolerating omitted or `null` values without failing.

#### Scenario: Decoding all canonical Antigravity payload fixtures
- **WHEN** each of the 11 canonical payload fixtures in `tests/fixtures/payloads/` (including minimal payloads and fixtures with unknown future fields) is decoded
- **THEN** decoding succeeds with `Valid` status, all present fields match the fixture values, and unrecognized keys are preserved in `extra` maps

#### Scenario: Decoding structured sandbox objects and omitted vim enabled flags
- **WHEN** a `stdin` JSON payload sets `"sandbox": {"enabled": false}` (or `{"enabled": true, "mode": "read-only"}` with extra keys) and `"vim": {"mode": "NORMAL"}` without `"enabled"`
- **THEN** decoding succeeds with `Valid` status, preserves unrecognized fields inside the sandbox object's `extra` map, and exposes both string and object sandbox forms through a unified accessor

#### Scenario: Null collection fields decode to empty defaults
- **WHEN** a `stdin` JSON payload explicitly sets `"subagents": null`, `"quota": null`, or `"model": null`
- **THEN** decoding succeeds with `Valid` status, `subagents` is empty, `quota` is empty, and `model` is `None`

#### Scenario: Empty or malformed stdin degrades without panicking
- **WHEN** `stdin` input is empty/whitespace-only or syntactically invalid JSON (or a non-object JSON root such as `[]` or `"hello"`)
- **THEN** decoding returns a default empty `StdinPayload` paired with `EmptyInput` or `Malformed` status without panicking

### Requirement: Normalized RenderContext and v2 Collector extension seam
The ingestion layer SHALL expose a normalized `RenderContext` combining the decoded payload, payload decode status, evaluation timestamp, transcript start state, optional Git and memory snapshots, and an opaque extension map populated by callers or registered v2 `Collector` implementations.

#### Scenario: Constructing a default RenderContext with custom collector extension data
- **WHEN** a caller constructs a `RenderContext` from a decoded payload and inserts or collects an entry for a custom v2 collector ID
- **THEN** the context retains the payload, exposes `effective_cwd()` with `workspace.current_dir` -> `cwd` -> `workspace.project_dir` precedence, and stores the extension value under its collector ID

### Requirement: Demand-driven collector planning scoped by render target
The demand planner SHALL inspect only the active render target (`StatusLine` lines or `Title` strip) in a `Config` and compute a `DataDemand` indicating exactly which local collectors (`transcript_start`, `git_core`, `git_diff_stats`, `git_worktree`, `git_remote`, `memory`, and custom collector IDs) are required.

#### Scenario: StatusLine demand vs Title demand isolation
- **WHEN** a `Config` places `git_status`, `git_worktree`, `git_remote`, `session_clock`, and `memory` on status line rows while `title.widgets` contains only `session_info` and `model`
- **THEN** `DataDemand::from_config(&config, RenderTarget::StatusLine)` requests all five collectors whereas `DataDemand::from_config(&config, RenderTarget::Title)` requests none

#### Scenario: Opting out of Git diff stats via widget option
- **WHEN** a `git_status` widget instance sets `options.show_diff_stats = false` (or `options.diff_stats = false`) and no other widget requests diff stats
- **THEN** `DataDemand` requests `git_core` while leaving `git_diff_stats` false

#### Scenario: Merging widget registry demands
- **WHEN** a downstream caller merges an additional `DataDemand` containing custom collector IDs or refined flags into a base `DataDemand`
- **THEN** all boolean flags are OR-combined and custom collector IDs are unioned deterministically

### Requirement: VCS eligibility gating with safe filesystem fallback
The ingestion layer SHALL determine Git collection eligibility from `stdin.vcs.type` first—allowing `"git"`, suppressing all Git collection for explicit non-Git types (`"jj"`, `"hg"`, or any other non-`"git"` string), and probing ancestor directories for a `.git` file or directory only when `vcs` is omitted.

#### Scenario: Explicit non-Git VCS suppresses Git collection even inside a Git directory
- **WHEN** a payload specifies `vcs.type` as `"jj"` or `"hg"` and points `cwd` at a directory containing `.git`
- **THEN** VCS gating resolves as non-Git and suppresses all Git collectors

#### Scenario: Omitted VCS field detects Git via ancestor `.git` file or directory
- **WHEN** a payload omits `vcs` and points `cwd` inside a nested subdirectory of a Git repository or linked worktree (where `.git` is a file)
- **THEN** VCS gating walks ancestors without spawning subprocesses, detects `.git`, and marks the directory Git-eligible

#### Scenario: Omitted VCS field outside any Git repository skips Git
- **WHEN** a payload omits `vcs` and points `cwd` at a temporary directory with no ancestor `.git` entry
- **THEN** VCS gating marks the directory ineligible so no `git` subprocess is spawned
