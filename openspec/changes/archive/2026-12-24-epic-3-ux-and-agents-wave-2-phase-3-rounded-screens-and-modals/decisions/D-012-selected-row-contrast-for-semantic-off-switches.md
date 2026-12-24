---
id: D-012
title: Selected-row contrast for semantic OFF switches
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-3-ux-and-agents-wave-2-phase-3-rounded-screens-and-modals
created_at: 2026-12-24T07:57:58Z
---

## Choice
Lift fg Color::DarkGray to Color::Gray and remove DIM only when a semantic OFF switch sits on a DarkGray-highlighted selected row

## Why
Preserves exact semantic_switch_spans styling when unselected while preventing illegible dark-gray-on-dark-gray text on active row selection
