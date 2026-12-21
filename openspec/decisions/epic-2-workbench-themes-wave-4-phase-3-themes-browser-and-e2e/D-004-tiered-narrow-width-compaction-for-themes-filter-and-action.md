---
id: D-004
title: Tiered narrow-width compaction for Themes filter and action rows
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-2-workbench-themes-wave-4-phase-3-themes-browser-and-e2e
created_at: 2026-12-21T13:48:09Z
---

## Choice
Degrade filter pills from [All (N)] to [All] to [Lay]/[Col]/[Cmp] and action labels from [Apply (Enter)] to [Apply] to [App] by row width while keeping [BG: Solid | Transparent] right-aligned/inline

## Why
Ensures zero overlapping hit rectangles and readable Theme BG state down to 40x12 without sacrificing live counts on standard viewports
