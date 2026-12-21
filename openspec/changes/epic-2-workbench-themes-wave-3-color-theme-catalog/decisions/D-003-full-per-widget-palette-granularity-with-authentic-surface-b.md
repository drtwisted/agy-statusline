---
id: D-003
title: Full per-widget palette granularity with authentic surface bg under use_theme_bg default false
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-2-workbench-themes-wave-3-color-theme-catalog
created_at: 2026-12-21T12:34:19Z
---

## Choice
Populate all 8 base/severity tokens, all 8 canonical WidgetCategory accents, and targeted per-widget overrides on all 16 Color themes, storing authentic upstream surface palette.bg on every dark and light theme while keeping GlobalConfig.use_theme_bg false by default

## Why
Prevents adjacent widgets on the same line from blending together, keeps terminals transparent by default, supports opt-in solid themed bar backgrounds on both dark and light terminals, and supplies authentic swatches for Wave 4 TUI Themes
