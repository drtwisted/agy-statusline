---
id: D-005
title: Three-phase atomic decomposition for Wave 1
mode: unattended
actor: agent
stage: planning
status: active
scope: change:epic-1-quota-labels-wave-1-widget-labels
created_at: 2026-12-16T19:27:13Z
tags: decomposition, phases, wave-1
---

## Choice
Decompose epic-1-quota-labels-wave-1-widget-labels into three sequential Tier 3 phases: (1) epic-1-quota-labels-wave-1-phase-1-label-schema-and-contract, (2) epic-1-quota-labels-wave-1-phase-2-catalog-label-migration, and (3) epic-1-quota-labels-wave-1-phase-3-inspector-label-and-empty-override.

## Why
Separates the schema/trait/helper foundation from the 33-widget catalog sweep and the TUI Inspector UI/input changes so each phase has a tight file footprint, independent unit/integration tests, and clear review boundaries.

## Alternatives
Combining schema and all 33 widgets in one phase (large diff mixing core API with catalog migration); splitting catalog migration per module into 5+ phases (excessive ceremony for mechanical helper adoption).

## Impact
Scaffolds three proposal-only Tier 3 phase handoffs ready for sequential apply-wave execution.
