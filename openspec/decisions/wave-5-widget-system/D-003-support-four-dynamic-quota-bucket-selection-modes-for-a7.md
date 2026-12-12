---
id: D-003
title: Support four dynamic quota bucket selection modes for A7
mode: attended
actor: human
stage: explore
status: active
scope: change:wave-5-widget-system
created_at: 2026-12-12T08:29:45Z
tags: explore, quota, a7
---

## Choice
A7 quota supports selection modes active_model (default, with lowest_remaining fallback), lowest_remaining, specific (explicit bucket key), and all (sorted compact summary with max_buckets cap), plus show_reset, unit, and show_bucket_name options

## Why
Handles dynamic/unknown Antigravity quota map keys cleanly while defaulting to the currently active model's quota

## Alternatives
Option B: support only lowest_remaining and specific bucket modes

## Impact
Phase 3 quota widget implements deterministic bucket resolution and tie-breaking
