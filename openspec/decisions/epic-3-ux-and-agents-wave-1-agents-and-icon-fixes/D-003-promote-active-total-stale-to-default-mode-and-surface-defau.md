---
id: D-003
title: Promote active_total_stale to default mode and surface Default (<glyph>) / None in Inspector Icon
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-3-ux-and-agents-wave-1-agents-and-icon-fixes
created_at: 2026-12-23T21:25:05Z
---

## Choice
Set active_total_stale as the default subagents mode while preserving active_total, total, active, and roles; cycle Inspector Icon through Default (omitted, shown as Default (<glyph>) when Nerd Font active), None (explicit empty string), and custom presets

## Why
Upgrades default subagents behavior without breaking explicit mode overrides and makes the 3-state Icon model self-explanatory in the TUI
