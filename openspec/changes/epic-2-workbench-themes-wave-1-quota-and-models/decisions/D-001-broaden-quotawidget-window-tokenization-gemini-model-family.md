---
id: D-001
title: Broaden QuotaWidget window tokenization, Gemini model family detection, and 18_000s 5h guard
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-2-workbench-themes-wave-1-quota-and-models
created_at: 2026-12-21T09:25:10Z
tags: wave-1, quota, models
---

## Choice
Classify case-insensitive 5h/5hr/5hour and weekly/7d/week tokens across -, _, /, :, whitespace, bare keys, and optional bucket extra metadata (window/period/interval); match gemini/3p family prefixes across delimiters; recognize gemini, neon, carbon, helium, and hydrogen as Gemini family; and enforce reset_in_seconds <= 18_000 on window: 5h (retaining None) while preferring >18_000 buckets on windowless window: weekly.

## Why
Prevents weekly buckets (>5h reset) from ever bleeding into a 5h quota widget on non-hyphenated or un-suffixed payloads while preserving live 3p-5h buckets without reset_in_seconds and legacy quota_buckets_and_cost.json (16_200s).

## Alternatives
Keep strict hyphen-only -5h/-weekly suffix parsing; drop None reset_in_seconds buckets under window: 5h (would hide live 3p-5h).

## Impact
Updates src/widgets/catalog/budget.rs and quota-window-and-family-modes spec in Wave 1 Phase 1.
