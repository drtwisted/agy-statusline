---
id: D-003
title: Trailing per-widget separator override precedence
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-5-themes-and-caps-wave-1-caps-and-center-mode
created_at: 2026-12-24T19:54:01Z
---

## Choice
Per-widget separator overrides the trailing separator emitted after that widget (Some("") suppresses it; explicit separator widget still takes highest precedence)

## Why
Matches left-to-right reading order and integrates cleanly with SeparatorSlotContext.left_instance without breaking explicit separator widgets.
