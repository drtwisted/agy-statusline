---
id: D-003
title: Reconcile IR column spans before and after RenderPostProcessor without double ANSI emission
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-6-phase-2-multiline-layout-budget-and-spans
created_at: 2026-12-12T11:53:35Z
---

## Choice
Split RenderedLine reconciliation into reconcile_runs (retaining non-empty runs, tiling [start_col, end_col), updating plain/display_width/widget_spans) and serialize_ansi, invoking reconcile_runs before RenderPostProcessor::process and finalize after it.

## Why
Post-processors (e.g., v2 gradients and cross-line Powerline alignment) need accurate pre-hook display_width and column bounds, while all post-hook mutations must propagate into plain, ansi, display_width, styled_runs, and widget_spans without encoding ANSI strings twice.

## Alternatives
Calling finalize twice (wasted SGR formatting) or skipping pre-hook reconciliation (leaving start_col/end_col/display_width zeroed during post-processing).

## Impact
src/render/pipeline.rs and src/render/layout.rs
