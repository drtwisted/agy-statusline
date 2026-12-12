---
id: D-003
title: Compact single-line drag-and-drop caveat for 60x20 viewport
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-8-phase-3-settings-window-and-workbench-prefs
created_at: 2026-12-12T19:03:55Z
---

## Choice
Render the drag-and-drop flakiness note as a single 53-char InfoNote row ('Note: May be flaky in some terminals, tmux, or SSH.')

## Why
Fits within the 60x20 inner modal width without clipping terminals/tmux/SSH while keeping the flat Settings row list compact
