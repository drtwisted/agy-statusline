---
id: D-001
title: Quota window suffix filtering, model-family matching, and TUI Inspector notice footer
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-1-quota-labels-wave-2-quota-modes
created_at: 2026-12-18T20:57:12Z
tags: quota, window, family, tui-inspector
---

## Choice
Classify case-insensitive -5h vs -weekly/-7d bucket suffixes; bypass window filter for selection=specific; keep all buckets on legacy windowless payloads and hide (no_data) when a windowed payload lacks the requested window; resolve active_model via exact model.id -> gemini/3p family -> lowest remaining in active family/pool; and render a compact dimmed option description/notice footer in the TUI Property Inspector

## Why
Matches live Antigravity payloads accurately without mislabeling weekly quota as 5h, preserves 100% legacy exact-model-ID compatibility, highlights the tightest limit under window=any, and explains window/selection behavior directly inside the TUI editor

## Alternatives
Prefer -5h over -weekly under window=any (rejected because lowest-remaining better surfaces the binding limit); omit Inspector hint footer (rejected because users need clear in-editor notice of window=any and missing-window hiding)
