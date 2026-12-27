---
id: D-003
title: Contrast-tuned accent steps for 5 tight built-in palettes on elevated surface/surface_alt
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-6-element-shapes-wave-1-phase-1-surface-schema-and-palettes
created_at: 2026-12-27T10:35:28Z
---

## Choice
Assigned authentic elevated surface/surface_alt ramps to all 16 palettes and applied minimal hue-preserving accent adjustments on 5 palettes where existing accents dipped below 3.0:1 against surface_alt: kanagawa-lotus (#e8e2b2/#ded7a7, lotusGreen #6f894e->#5e7542, lotusOrange #cc6d00->#b05b00), catppuccin-latte (Mantle #e6e9ef/Crust #dce0e8, Teal #179299->#15848b, Maroon #e64553->#df3e4c, layout/worktree Subtext0 #6c6f85), gruvbox-light (bg0_s #f2e5bc/soft #e8dbb2, amber #b57614->#a4690e), rose-pine (surface #1f1d2e/overlay #26233a, w_memory/w_git_worktree Moon Pine #3e8fb0), nord (nord1 #3b4252/nord2 #434c5e, critical #bf616a->#db838c). The remaining 11 palettes required zero accent changes.

## Why
Guarantees lum(bg) < lum(surface) < lum(surface_alt) for dark themes, lum(bg) > lum(surface) > lum(surface_alt) for light themes, fg >= 4.5:1, and every severity/widget accent >= 3.0:1 on bg, surface, and surface_alt while preserving each theme's authentic surface hierarchy.
