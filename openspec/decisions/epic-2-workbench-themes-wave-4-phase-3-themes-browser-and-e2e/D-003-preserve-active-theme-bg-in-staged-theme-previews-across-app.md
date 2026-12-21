---
id: D-003
title: Preserve active Theme BG in staged theme previews across apply scopes
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-2-workbench-themes-wave-4-phase-3-themes-browser-and-e2e
created_at: 2026-12-21T13:48:09Z
---

## Choice
stage_theme_preview overrides staged result.config.globals.use_theme_bg with app.config.globals.use_theme_bg while keeping apply_selected_theme faithful to apply_preset

## Why
Allows live Theme BG toggling via b or click to update [BG: Solid | Transparent] and [4] Live Preview immediately even when ThemeApplyMode::Full is selected, without altering FullReset commit semantics
