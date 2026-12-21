---
id: D-004
title: Replace no-op Inspector [Apply] with [+ Duplicate] at widget_index + 1 and explicit Draft vs Placed headers
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-2-workbench-themes-wave-1-quota-and-models
created_at: 2026-12-21T09:25:10Z
tags: wave-1, tui, inspector
---

## Choice
Replace InspectorRow::ActionApply on placed status bar and title widgets with [+ Duplicate] (cloning the inspected WidgetInstance, inserting at widget_index + 1 via an undoable mutation, and focusing the new copy) and render unmistakable Draft: <Name> (Gallery) vs Placed: <Name> (Line N #M / Title #M) Inspector headers.

## Why
Inspector edits already apply live, making [Apply] a misleading no-op; [+ Duplicate] makes adding paired 5h + weekly quota widgets a two-step workflow and clarifies whether edits target a Gallery draft or a placed widget.

## Alternatives
Keep [Apply] alongside [+ Duplicate]; append duplicate to end of line instead of widget_index + 1.

## Impact
Updates src/tui/inspector.rs, src/tui/interaction.rs, and TUI inspector tests in Wave 1 Phase 3.
