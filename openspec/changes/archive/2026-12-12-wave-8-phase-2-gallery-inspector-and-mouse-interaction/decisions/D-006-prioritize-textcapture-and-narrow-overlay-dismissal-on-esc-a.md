---
id: D-006
title: Prioritize TextCapture and narrow overlay dismissal on Esc and Tab
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-8-phase-2-gallery-inspector-and-mouse-interaction
created_at: 2026-12-12T18:39:14Z
---

## Choice
Route Esc to cancel TextCapture first, then clear active selection and close narrow overlay Inspector; route Tab to close an open narrow overlay before switching tabs

## Why
Ensures single-keypress overlay dismissal on 80x24 and 60x20 viewports while keeping text capture and active deselection deterministic
