# Tasks

## 1. SubagentsWidget Rolling Mode and Mock Scenarios

- [x] 1.1 Update `src/widgets/catalog/agent.rs` to import `crate::ingest::is_subagent_active` (removing the duplicate private helper), add `"active_total_stale"` as the first and default variant in `SUBAGENT_MODES` while preserving `"active_total"`, `"total"`, `"active"`, and `"roles"`, read `(active, total, stale)` from `ctx.subagents_tracker` (with payload fallback), emit `SpanRole::Paren` `" ("` + `SpanRole::Muted` `<stale>` + `SpanRole::Paren` `")"` only when `stale > 0`, and update `HideSignals` so `(0, 0, stale > 0)` stays visible in `active_total_stale` mode while `(0, 0, 0)` hides cleanly; verify `cargo test --lib widgets::catalog::agent` passes.
- [x] 1.2 Populate `subagents_tracker` on `MockScenario` contexts in `src/widgets/mocks.rs` (`Working`: `active=1, total=2, stale=2`; `HighContext`: `active=2, total=3, stale=4`; `ToolConfirm`: `active=1, total=1, stale=0`; `Idle`/`Error`: `None`) and verify `cargo test --lib widgets::mocks` passes.

## 2. Integration Tests and Workspace Verification

- [x] 2.1 Add and update tests in `src/widgets/catalog/agent.rs`, `tests/widgets_agent_session_env.rs`, and `tests/widgets_git_layout_and_catalog.rs` (plus any affected preview/snapshot tests) covering all five `subagents` modes, `dim_parens` span roles, zero-stale omission, `0/0 (stale)` archived visibility/hiding, end-to-end `ingest_from_bytes` -> `SubagentsWidget` rendering, and updated mock outputs, and verify `cargo test` and `cargo clippy --all-targets -- -D warnings` pass.

## Workflow follow-up

- Run independent Step 2 verification (`VERDICT: PASS`), sync `widgets-agent-session-and-env` spec, archive `epic-3-ux-and-agents-wave-1-phase-2-subagents-widget-and-mocks`, run `decisions.py sync`, and tick Task `2.2` in `epic-3-ux-and-agents-wave-1-agents-and-icon-fixes/tasks.md`.
