---
id: D-003
title: Explicit cap_join mode with surface_alt alternation and thin-divider fallback
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-6-element-shapes-wave-1-surface-and-shape-engine
created_at: 2026-12-27T10:21:02Z
---

## Choice
Add explicit cap_join (standalone default | chained) on GlobalConfig/VisualGlobals, add ThemePalette.surface_alt across all 16 built-in Color palettes for automatic alternating chained fills, and emit matching thin Powerline dividers whenever touching chained segments share identical bg

## Why
Prevents invisible fg == bg Powerline arrows, avoids conflating zero-gap standalone pills with chained Powerline, and produces rich chained bars out of the box
