---
id: D-005
title: Three-phase atomic decomposition for Wave 1
mode: attended
actor: joint
stage: planning
status: active
scope: change:epic-2-workbench-themes-wave-1-quota-and-models
created_at: 2026-12-21T09:25:11Z
tags: wave-1, planning, phases
---

## Choice
Decompose epic-2-workbench-themes-wave-1-quota-and-models into three sequential Tier 3 phases: phase-1-quota-isolation-and-model-dedup, phase-2-google-model-mocks-and-snapshots, and phase-3-stale-hook-diagnostics-and-inspector-ux.

## Why
Separates widget behavioral logic (Phase 1) from mock/golden snapshot regeneration (Phase 2) and host diagnostics + TUI Inspector UX (Phase 3), keeping each phase small, cohesive, and independently verifiable.

## Alternatives
Combine Phases 1 and 2 into one large diff mixing widget logic with snapshot updates; split host diagnostics and Inspector UX into 4 phases.

## Impact
Scaffolds 3 proposal-only Tier 3 phase handoffs under openspec/changes/.
