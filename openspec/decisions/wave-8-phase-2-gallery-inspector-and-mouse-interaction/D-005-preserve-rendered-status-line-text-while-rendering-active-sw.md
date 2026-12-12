---
id: D-005
title: Preserve rendered status line text while rendering Active/Swap/Place feedback
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-8-phase-2-gallery-inspector-and-mouse-interaction
created_at: 2026-12-12T18:39:13Z
---

## Choice
Apply color/modifier highlights to widget spans in preview_line_rects and render [ACTIVE]/[SWAP]/[PLACE] badges in bottom_header and Window Title strip

## Why
Surfaces clear mouse placement and swap indicators without altering RenderedLine plain characters
