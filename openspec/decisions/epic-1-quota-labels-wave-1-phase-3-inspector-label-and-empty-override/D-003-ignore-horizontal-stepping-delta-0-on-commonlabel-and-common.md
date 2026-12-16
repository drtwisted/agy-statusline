---
id: D-003
title: Ignore horizontal stepping (delta != 0) on CommonLabel and CommonLabelReset
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-1-quota-labels-wave-1-phase-3-inspector-label-and-empty-override
created_at: 2026-12-16T20:04:34Z
---

## Choice
Return false early in apply_inspector_row when delta != 0 for both InspectorRow::CommonLabel and InspectorRow::CommonLabelReset, leaving InspectorRow::OptionText unchanged.

## Why
Prevents accidental text capture or label reset when pressing h/l/Left/Right while scanning Inspector rows, while Enter, Space, and mouse clicks pass delta == 0.

## Alternatives
Allow h/l to open CommonLabel text capture like OptionText, or guard only CommonLabelReset.

## Impact
Matches design.md trade-off notes and preserves existing OptionText behavior.
