---
id: D-005
title: Atomic two-phase decomposition for epic-1-quota-labels-wave-2-quota-modes
mode: attended
actor: joint
stage: planning
status: active
scope: change:epic-1-quota-labels-wave-2-quota-modes
created_at: 2026-12-18T20:57:13Z
tags: wave-2, phase-decomposition
---

## Choice
Decompose Wave 2 into two sequential atomic Tier 3 phases under epic-1-quota-labels-wave-2: (1) epic-1-quota-labels-wave-2-phase-1-quota-window-family-and-labels, (2) epic-1-quota-labels-wave-2-phase-2-mocks-fixtures-presets-and-e2e

## Why
Separates core quota resolution/labeling/options logic from mock/fixture/preset updates and TUI Inspector notice + E2E verification so each phase is small, cohesive, and independently testable

## Alternatives
Single monolithic phase (mixes core quota widget semantics, mocks/fixtures, Inspector UI footer, and golden/E2E tests in one large diff); three phases splitting Inspector footer out separately (unnecessary overhead for a small Inspector footer paired with Wave 2 TUI E2E)
