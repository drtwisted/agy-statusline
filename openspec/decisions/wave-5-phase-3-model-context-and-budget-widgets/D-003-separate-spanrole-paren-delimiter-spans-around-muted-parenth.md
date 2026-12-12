---
id: D-003
title: Separate SpanRole::Paren delimiter spans around muted parenthesized details
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-5-phase-3-model-context-and-budget-widgets
created_at: 2026-12-12T09:04:42Z
tags: widgets, phase-3, span-role
---

## Choice
Emit separate OutputSpan::paren("("), OutputSpan::muted(...), and OutputSpan::paren(")") spans in Phase 3 widgets rather than one combined Paren span.

## Why
Follows WidgetContract SpanRole::Paren ("Surrounding parentheses or brackets") and Wave 5 Phase 3 design.md so Wave 6 dim_parens dims only parentheses while keeping inner effort/token/reset/subagent text readable.

## Alternatives
Wrapping the full " (detail)" suffix in a single SpanRole::Paren span.

## Impact
Consistent dim_parens behavior in Wave 6 renderer across model, context_window, tokens, quota, and cost.
