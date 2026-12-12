---
id: D-003
title: Hide unavailable session_clock and disabled vim_mode cleanly
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-5-phase-2-agent-session-and-env-widgets
created_at: 2026-12-12T08:50:58Z
tags: session_clock, vim_mode, hide-signals
---

## Choice
session_clock returns WidgetOutput::Hidden on Pending/Invalid transcript states (with no_data=true, is_empty=true) and vim_mode returns WidgetOutput::Hidden when vim.enabled != Some(true) (with is_default_value=true, is_empty=true).

## Why
Built-in presets (detailed, nerd-font) place session_clock without hide_when and expect it to appear only after turn 1 flushes, and disabled Vim mode should not display stale mode strings.

## Alternatives
Emit placeholder text such as "--" or "OFF" when hide_when is empty.

## Impact
Prevents noisy placeholders in default status lines while preserving E7 hide signals.
