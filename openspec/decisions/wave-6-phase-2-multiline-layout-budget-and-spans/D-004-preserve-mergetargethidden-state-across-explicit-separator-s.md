---
id: D-004
title: Preserve MergeTargetHidden state across explicit separator slots and redistribute flex spare width after Stage 2 stops
mode: unattended
actor: agent
stage: implementation
status: superseded
scope: change:wave-6-phase-2-multiline-layout-budget-and-spans
created_at: 2026-12-12T11:53:36Z
---

## Choice
Explicit separator widgets receive merge_target_hidden without mutating prev_hidden for subsequent content widgets, and if Stage 2 priority hiding reduces content_and_sep_width below max_width, remaining spare columns are distributed across surviving active FlexSpacers.

## Why
Prevents empty or explicit separators from masking a preceding hidden merge target or falsely triggering MergeTargetHidden on a visible predecessor, and prevents left/right groups separated by a FlexSpacer from colliding with 0 gap after a low-priority widget drops.

## Alternatives
Letting separator widgets reset prev_hidden or locking FlexSpacers permanently to 0 once Stage 2 enters.

## Impact
src/render/layout.rs
