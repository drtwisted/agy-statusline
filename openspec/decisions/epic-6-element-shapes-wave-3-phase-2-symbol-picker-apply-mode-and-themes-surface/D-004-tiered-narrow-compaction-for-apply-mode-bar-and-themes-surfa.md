---
id: D-004
title: Tiered narrow compaction for Apply Mode bar and Themes Surface Alt label
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-6-element-shapes-wave-3-phase-2-symbol-picker-apply-mode-and-themes-surface
created_at: 2026-12-27T19:44:45Z
---

## Choice
Use 4 width tiers in render_apply_mode_bar (>=56 full Apply:, >=39 Apply:+compact, >=35 m:+compact, <35 bare compact) and shorten 'Surface Alt' to 'Alt' below 26 cols in Themes details.

## Why
Ensures all 4 Apply Mode pills fit with zero overlap down to 40x12 and prevents horizontal wrapping artifacts in narrow Themes detail panes while preserving NerdFontMode::Off PUA-free parity.
