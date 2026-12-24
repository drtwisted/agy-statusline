---
id: D-003
title: Full interaction parity for Live Preview Edit mode via RenderOptions::edit_mode
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-5-themes-and-caps-wave-2-pickers-and-preview-ux
created_at: 2026-12-24T20:20:49Z
---

## Choice
Drive Live Preview Edit mode (default) via opt-in RenderOptions::edit_mode emitting genuine WidgetHitSpans for flex_spacer guides and dimmed hidden-widget/separator chips, supporting full inspect, swap, reorder, and delete parity, toggled via 'e' or a clickable Edit/In Use header pill in [4]

## Why
Reuses the single layout engine for exact hit-testing and full editability of every widget while keeping In-Use mode and piped CLI output completely untouched.
