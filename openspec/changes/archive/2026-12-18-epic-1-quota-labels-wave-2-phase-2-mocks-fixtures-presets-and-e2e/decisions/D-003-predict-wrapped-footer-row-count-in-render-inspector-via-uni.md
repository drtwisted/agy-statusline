---
id: D-003
title: Predict wrapped footer row count in render_inspector via unicode display-width word wrapping
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-1-quota-labels-wave-2-phase-2-mocks-fixtures-presets-and-e2e
created_at: 2026-12-18T21:19:06Z
tags: tui, inspector, layout
---

## Choice
Compute footer_h with a unicode-width word-wrap helper matching Ratatui Wrap { trim: true }, clamped to 1..=max_footer_h (1 for height 6..=7, 2 for 8..=11, 3 for >=12) and capped by avail_h - 1.

## Why
Prevents over-reserving 3 rows for short 1-line hints on tall panes while ensuring 128-char notices like quota.window render unclipped on 46-column panes without overlapping row_rects.

## Alternatives
Fixed 1-row footer (clips quota.window), fixed 3-row footer (wastes vertical space), or Ratatui unstable line_count feature.

## Impact
src/tui/inspector.rs
