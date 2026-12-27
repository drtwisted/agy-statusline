---
id: D-004
title: Three-wave dependency decomposition for epic-6-element-shapes
mode: unattended
actor: agent
stage: planning
status: active
scope: change:epic-6-element-shapes
created_at: 2026-12-27T09:52:53Z
---

## Choice
Decompose into 3 sequential waves: wave-1-surface-and-shape-engine (schema, palette.surface, fill mode, cutout/chained render), wave-2-cap-presets-and-cli (cap shape catalog, surface-based pilled/powerline presets, CLI helper), and wave-3-tui-cap-style-ux (Option A Settings Cap Style selector, Themes/Inspector polish, TestBackend E2E)

## Why
Establishes stable rendering, palette, and schema contracts first in Wave 1 before layering presets/CLI in Wave 2 and interactive TUI controls in Wave 3
