---
id: D-004
title: Gate +/- keys inside Settings to stepper and selector rows
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-8-phase-3-settings-window-and-workbench-prefs
created_at: 2026-12-12T19:03:55Z
---

## Choice
Only apply +/- deltas on numeric, separator, mode, and color value rows while Settings is open, trapping +/- from mutating background lines

## Why
Prevents accidental checkbox toggles on +/- while maintaining modal isolation and ergonomic stepping
