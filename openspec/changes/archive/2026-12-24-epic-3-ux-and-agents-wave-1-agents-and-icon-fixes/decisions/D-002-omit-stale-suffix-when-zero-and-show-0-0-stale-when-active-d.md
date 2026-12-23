---
id: D-002
title: Omit stale suffix when zero and show 0/0 (stale) when active drops to zero
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-3-ux-and-agents-wave-1-agents-and-icon-fixes
created_at: 2026-12-23T21:25:05Z
---

## Choice
Omit the (stale) suffix while stale == 0 (showing 1/2), append (stale) once stale > 0 (1/2 (4)), and display 0/0 (stale) after active reaches zero with archived subagents

## Why
Avoids noisy (0) clutter before any subagent batch has archived while clearly communicating 0 active / 0 current batch / N archived
