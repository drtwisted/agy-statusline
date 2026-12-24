---
id: D-003
title: Set explicit bg(Color::Reset) on selected_row_line right cap
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-4-rounded-pills-ux-wave-1-phase-1-pill-row-and-form-primitives
created_at: 2026-12-24T10:26:51Z
---

## Choice
Emit Span::styled(icons.pill_right, Style::default().fg(Color::DarkGray).bg(Color::Reset)) on selected_row_line

## Why
Explicitly resets any stale cell background behind the right rounded cap at column width - 1 and matches the spec requirement literally.
