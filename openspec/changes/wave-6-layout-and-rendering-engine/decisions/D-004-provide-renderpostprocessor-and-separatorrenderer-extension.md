---
id: D-004
title: Provide RenderPostProcessor and SeparatorRenderer extension seams for v2 Gradients and Powerline
mode: attended
actor: human
stage: explore
status: active
scope: change:wave-6-layout-and-rendering-engine
created_at: 2026-12-12T11:20:21Z
tags: explore, extensibility, v2-seams, gradients, powerline
---

## Choice
Structure src/render/ as a 4-stage pipeline with pluggable RenderPostProcessor (operating on laid-out Vec<RenderedLine> with cross-line StyledRun and span visibility) and SeparatorRenderer trait hooks, defaulting to zero-cost no-op v1 implementations while handling ColorLevel downsampling cleanly

## Why
Allows v2 per-widget/whole-line Gradients (E4) and Powerline caps/arrows/cross-line column alignment (E8) to layer in without rewriting layout math, width measurement, merge rules, or hit spans

## Alternatives
Option B: hardcode v1 styling and separator loops without post-layout hooks

## Impact
Clean, minimal v2 extension points in src/render/pipeline.rs with zero v1 runtime overhead
