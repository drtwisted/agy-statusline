---
id: D-004
title: HideSignals::from_context VCS fallback for synthetic contexts
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-5-phase-1-widget-contract-registry-and-mocks
created_at: 2026-12-12T08:38:18Z
---

## Choice
Treat omitted stdin.vcs as Git-present when ctx.git carries any populated Git snapshot, while honoring ExplicitNonGit unconditionally; treat is_idle as false when tool_confirmation_pending is true.

## Why
Mock scenarios and unit tests use synthetic cwd paths not backed by .git on disk; checking ctx.git prevents false no_vcs hiding while preserving explicit non-Git suppression.
