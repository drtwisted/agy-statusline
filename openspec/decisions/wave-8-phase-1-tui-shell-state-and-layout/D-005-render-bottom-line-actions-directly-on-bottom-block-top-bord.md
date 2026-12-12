---
id: D-005
title: Render bottom line actions directly on bottom block top border row
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-8-phase-1-tui-shell-state-and-layout
created_at: 2026-12-12T18:19:52Z
---

## Choice
Render [+Line] [-Line] [Clone] [Clear] labels and spacing at the exact bottom_header coordinates computed in WorkbenchLayout::line_action_rects.

## Why
Keeps visual button positions and mouse hit-target Rects 1:1 synchronized and preserves full 4-button visibility down to the 40-column minimum viewport without adding extra vertical rows.
