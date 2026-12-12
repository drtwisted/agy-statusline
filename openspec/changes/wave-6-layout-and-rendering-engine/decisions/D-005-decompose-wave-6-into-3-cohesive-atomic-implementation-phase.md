---
id: D-005
title: Decompose Wave 6 into 3 cohesive atomic implementation phases
mode: attended
actor: joint
stage: planning
status: active
scope: change:wave-6-layout-and-rendering-engine
created_at: 2026-12-12T11:20:21Z
tags: planning, decomposition, phases
---

## Choice
Split Wave 6 into 3 sequential phases: Phase 1 (width, color downsampling, SGR/OSC 8 emission, style & merge semantics), Phase 2 (multi-line layout engine, flex/overflow budget solver, structured IR & hit spans, v2 post-processor hook), Phase 3 (--title plain-text renderer, unified RenderEngine facade, and full preset/mock/fixture golden & width-compliance integration verification)

## Why
Each phase delivers an independently testable architectural layer with clear upstream-to-downstream contracts and bounded review scope

## Alternatives
2 larger phases combining layout and title rendering, or 4 granular phases separating width from color

## Impact
Scaffolds wave-6-phase-1 through wave-6-phase-3 proposal-only handoffs
