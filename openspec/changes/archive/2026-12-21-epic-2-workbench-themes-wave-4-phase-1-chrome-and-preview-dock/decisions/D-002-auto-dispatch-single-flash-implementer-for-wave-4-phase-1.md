---
id: D-002
title: Auto-dispatch single flash implementer for Wave 4 Phase 1
mode: unattended
actor: agent
stage: dispatch
status: active
scope: change:epic-2-workbench-themes-wave-4-phase-1-chrome-and-preview-dock
created_at: 2026-12-21T13:19:52Z
---

## Choice
Dispatch 1 lower-tier self subagent (invoke_subagent Model=flash / Hydrogen High) sequentially for tasks 1.1..1.4 scoped to src/tui/{layout,chrome,mod,input,interaction}.rs and TUI layout/shell/e2e tests

## Why
Phase 1 has 4 sequential tasks (<= 5) with validated specs/tasks, tightly coupled TUI layout/chrome scope, and no tier override needed
