---
id: D-005
title: Decompose Wave 5 into 4 phases grouped by architectural domain
mode: attended
actor: joint
stage: planning
status: active
scope: change:wave-5-widget-system
created_at: 2026-12-12T08:29:45Z
tags: planning, decomposition, architecture
---

## Choice
Split Wave 5 into: Phase 1 (contract, registry, E7 hiding, E6 formatters, mocks, additive IDs/demand), Phase 2 (agent runtime, modes, session/clock, workspace & host env), Phase 3 (model, context, tokens, quota, cost telemetry/budget), and Phase 4 (Git VCS + layout/composition widgets + full catalog verification)

## Why
Groups widgets by shared data sources, formatting subsystems, and architectural responsibility rather than a native-vs-extra split, allowing Phases 2-4 to depend cleanly only on Phase 1

## Alternatives
3-phase split grouping widgets as Antigravity-native vs. transcript/git/utility

## Impact
Scaffolds 4 atomic proposal-only wave-5-phase-* handoffs
