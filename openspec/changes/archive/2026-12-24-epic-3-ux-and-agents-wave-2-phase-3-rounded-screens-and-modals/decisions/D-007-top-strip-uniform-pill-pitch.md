---
id: D-007
title: Top strip uniform pill pitch
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-3-ux-and-agents-wave-2-phase-3-rounded-screens-and-modals
created_at: 2026-12-24T07:53:12Z
---

## Choice
Reserve 1-cell cap slots on all tabs when show_tab_icons is active and raise show_tab_icons threshold to >= 84 cols

## Why
Keeps WorkbenchLayout::compute_for_frame signature unchanged, prevents horizontal tab jitter when switching tabs, and prevents clipping of the dirty dot and Settings pill
