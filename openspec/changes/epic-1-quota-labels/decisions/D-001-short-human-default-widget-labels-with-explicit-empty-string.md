---
id: D-001
title: Short human default widget labels with explicit empty-string hide
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-1-quota-labels
created_at: 2026-12-16T19:15:51Z
tags: labels, ux, explore
---

## Choice
Widgets use short human-readable default labels (or empty when none is needed) that users can override to any string or clear to empty string to hide, and never display raw JSON payload field keys by default.

## Why
Prevents leaking internal payload keys such as gemini-5h or payload.product while keeping status bars readable out of the box and fully customizable.

## Alternatives
Value-only by default with opt-in label; Full template/format strings.

## Impact
Applies across the widget catalog and requires fixing TUI Inspector empty-string persistence for non-empty defaults.
