---
id: D-002
title: Scope openspec/config.yaml TUI rules conditionally to src/tui changes
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines
created_at: 2026-12-24T16:15:11Z
---

## Choice
Populate openspec/config.yaml with a concise TUI-aware project context block plus conditional per-artifact rules ('When touching src/tui/...') across proposal, specs, design, and tasks

## Why
Enforces Option A TUI guidelines automatically during OpenSpec planning and verification of TUI work without adding noise to non-TUI CLI, renderer, or widget changes.
