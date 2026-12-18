---
id: D-003
title: Quota 5h and weekly modes inside existing quota widget
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-1-quota-labels
created_at: 2026-12-16T19:16:02Z
tags: quota, 5h, modes, explore
---

## Choice
Option 2A: Keep 5-hour and weekly rate limits as modes inside the existing quota widget by adding an orthogonal window option (5h default, weekly, any) plus Gemini/3P active-model family matching (with backward-compatible exact model.id fallback), keeping remaining percentage/amount and optional reset countdown.

## Why
Matches real Antigravity CLI quota payloads (gemini-5h, gemini-weekly, 3p-5h, 3p-weekly) without multiplying standalone widget types or expanding scope into used-percent/progress bars.

## Alternatives
Dedicated quota_5h/quota_weekly widget types; Option 2B adding used-percent and inline progress bar styles.

## Impact
Wave 2 will update QuotaWidget options/resolution, mocks.rs scenarios, replay fixtures, and presets.
