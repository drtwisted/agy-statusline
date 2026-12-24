---
id: D-003
title: Adapt Color Picker modal anchor across viewport heights down to 40x12
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-3-ux-and-agents-wave-3-visual-color-picker
created_at: 2026-12-24T08:24:17Z
---

## Choice
Anchor the Color Picker modal inside middle_area whenever middle_area.height >= 12 (keeping [4] Live Preview visible below), and expand to full terminal frame with compact tabs and inline footer swatch preview when middle_area.height < 12 down to 40x12

## Why
Preserves live statusline feedback across 60x20..160x45 while keeping every tab and control usable without overflow at 40x12
