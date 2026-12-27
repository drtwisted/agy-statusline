---
id: D-003
title: Store apply_mode_rects on SymbolPickerLayoutRects and commit GlobalCap via mutate_config
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-6-element-shapes-wave-3-phase-2-symbol-picker-apply-mode-and-themes-surface
created_at: 2026-12-27T19:44:44Z
---

## Choice
Store apply_mode_rects inside SymbolPickerLayoutRects alongside tab_rects/grid_cell_rects, and bypass the staged==original early-return for GlobalCap in apply_symbol_picker so mutate_config handles change detection.

## Why
Keeps all SymbolPicker mouse hit rects in one cleared struct and allows switching SymbolApplyMode (e.g., ThisEdge -> MirrorPair) on an already-staged glyph to commit cleanly as one undoable edit without pushing no-op snapshots.
