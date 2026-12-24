---
id: D-005
title: Wave 1 three-phase decomposition, zero-jitter right gutter, and narrow cap fallback
mode: attended
actor: joint
stage: planning
status: active
scope: change:epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights
created_at: 2026-12-24T09:52:26Z
---

## Choice
Decompose Wave 1 into 3 atomic phases (primitives -> bars/gallery/themes/picker caps -> form alignment/buttons/E2E), reserve a consistent 1-col right gutter on unselected and selected form rows under Nerd Font ON to eliminate horizontal jitter, return (Line<'static>, control_offset) from style helpers, and omit caps when allocated width < display_width(label) + 2

## Why
Keeps controls horizontally stable when moving row selection, makes hit-rect offset calculation exact and unit-testable, and preserves legibility down to 40x12.
