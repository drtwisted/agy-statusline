---
id: D-002
title: Resolve line overflow via flex collapse, priority hiding, and grapheme-safe ellipsis truncation
mode: attended
actor: human
stage: explore
status: active
scope: change:wave-6-layout-and-rendering-engine
created_at: 2026-12-12T11:20:21Z
tags: explore, layout, overflow, width
---

## Choice
Resolve terminal_width from RenderOptions override -> stdin.terminal_width -> COLUMNS env -> unbounded (None, flex spacers collapse to 1 space). On overflow: (1) collapse flex spacers to 0 cells, (2) hide lowest-priority widgets one by one (highest priority u8 first, default 128, tie-break right-to-left) pruning orphaned separators and MergeTargetHidden dependents while keeping the highest-priority widget visible, (3) truncate widest surviving widget(s) on grapheme boundaries with ASCII '...' (hard-clipping when remaining budget < 4 cells)

## Why
Matches WidgetInstance.priority semantics from Wave 2 presets (builtin_compact), avoids leaving broken trailing separators, and guarantees every line strictly fits terminal_width even at 40 columns

## Alternatives
Option B: truncate wide widgets to a minimum width before hiding lower-priority widgets

## Impact
Deterministic budget solver in src/render/layout.rs with full narrow-terminal compliance
