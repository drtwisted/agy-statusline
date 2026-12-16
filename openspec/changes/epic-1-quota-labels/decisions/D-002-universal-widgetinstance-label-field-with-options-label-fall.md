---
id: D-002
title: Universal WidgetInstance.label field with options.label fallback
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-1-quota-labels
created_at: 2026-12-16T19:15:56Z
tags: schema, labels, tui, explore
---

## Choice
Option 1A: Add an optional common label field on WidgetInstance editable in TUI Inspector Common Styling for every widget, falling back to legacy options.label for backward compatibility and then to each widget's short human default.

## Why
Gives every widget consistent label configuration in Common Styling without requiring per-widget duplication, while keeping existing configs using options.label working.

## Alternatives
Option 1B: Per-widget options.label only with no WidgetInstance schema change.

## Impact
Wave 1 will update WidgetInstance schema, shared label resolution helper, TUI Inspector Common Styling, and widget catalog.
