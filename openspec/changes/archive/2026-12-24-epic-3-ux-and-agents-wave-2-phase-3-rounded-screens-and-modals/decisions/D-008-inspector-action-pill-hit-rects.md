---
id: D-008
title: Inspector action pill hit rects
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-3-ux-and-agents-wave-2-phase-3-rounded-screens-and-modals
created_at: 2026-12-24T07:55:12Z
---

## Choice
Restrict row_rects for Inspector action button rows to exact rendered ( <label> ) pill bounds starting after the 2-cell row prefix

## Why
Keeps mouse click targets pixel-aligned with rendered soft pills while preserving full-row selection highlight rendering
