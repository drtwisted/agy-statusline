---
id: D-001
title: Responsive TUI breakpoints and narrow-terminal Inspector collapse
mode: attended
actor: joint
stage: explore
status: active
scope: change:wave-8-interactive-workbench-tui
created_at: 2026-12-12T18:04:53Z
tags: tui, layout, responsive
---

## Choice
Use 4 column breakpoints: >=150 cols (3-col Gallery + Right Inspector), 100..149 cols (2-col Gallery + Right Inspector), 70..99 cols (2-col Gallery + on-demand overlay/drawer Inspector keeping Top Title and Bottom Status bars visible), <70 cols (1-col Gallery + overlay Inspector, with resize prompt below 40x12)

## Why
Preserves live widget preview readability across 80-col, 120-col, and 160+-col terminals without crushing tile columns or hiding live preview bars

## Alternatives
Vertical split stacking Gallery above Inspector on narrow terminals (too few rows on 80x24)
