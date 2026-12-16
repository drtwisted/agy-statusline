---
id: D-003
title: Retire legacy options.label from context_window and session_clock Inspector options
mode: attended
actor: joint
stage: explore
status: active
scope: change:epic-1-quota-labels-wave-1-widget-labels
created_at: 2026-12-16T19:27:13Z
tags: compat, inspector, options, wave-1
---

## Choice
Remove the per-widget label OptionDescriptor from CONTEXT_WINDOW_OPTIONS and SESSION_CLOCK_OPTIONS so the Inspector displays only the Common Styling label control, while retaining runtime fallback to instance.options["label"] and migrating/cleaning legacy options["label"] when edited in the Inspector. Keep options.label in Widget Options for tool_confirmation (Alert Label) and link (Visible Label).

## Why
Eliminates duplicate label controls in the Property Inspector while maintaining full schemaVersion 1 backward compatibility for existing config files.

## Alternatives
Keeping duplicate label rows in both Widget Options and Common Styling (confusing precedence and UX); dropping runtime options.label fallback (breaks existing configs).

## Impact
Phase 2 updates option descriptors and Phase 3 handles legacy options.label cleanup on Common Styling label edits/resets.
