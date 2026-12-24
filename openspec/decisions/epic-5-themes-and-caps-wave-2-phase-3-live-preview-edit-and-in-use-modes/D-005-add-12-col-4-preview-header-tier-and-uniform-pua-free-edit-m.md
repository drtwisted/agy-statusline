---
id: D-005
title: Add 12-col '4 Preview' header tier and uniform PUA-free Edit-mode chips
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-5-themes-and-caps-wave-2-phase-3-live-preview-edit-and-in-use-modes
created_at: 2026-12-24T21:16:12Z
---

## Choice
Render explicit separator widgets as dimmed '◌ sep' chips with thin 1-col spacing (no redundant default separators) and add a 12-col '─ 4 Preview ' header tier alongside the tiered Edit/In-Use toggle pill

## Why
Guarantees zero BMP PUA and clean separation around ghost chips, preserves zero overlap across all 9 canonical viewports (160x45..40x12), and keeps all 559 pre-existing tests passing with zero weakened assertions
