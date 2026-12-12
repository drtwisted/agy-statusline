---
id: D-004
title: Separate Inspector viewport clamping from keyboard auto-scroll
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-8-phase-2-gallery-inspector-and-mouse-interaction
created_at: 2026-12-12T18:39:13Z
---

## Choice
Call InspectorState::clamp during render_inspector and reserve ensure_visible for keyboard navigation

## Why
Avoids snapping mouse-wheel scroll_offset back to an off-screen selected_row on the next frame draw
