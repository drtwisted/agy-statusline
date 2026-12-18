---
id: D-004
title: Real-shape 4-bucket MockScenario, 12th live replay fixture, and unchanged Config::default()
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-1-quota-labels-wave-2-quota-modes
created_at: 2026-12-18T20:57:12Z
tags: mocks, fixtures, presets
---

## Choice
Update all 5 MockScenario contexts in src/widgets/mocks.rs to emit real Antigravity 4-bucket keys (gemini-5h, gemini-weekly, 3p-5h, 3p-weekly); preserve all 11 existing legacy fixtures intact and add a 12th canonical fixture antigravity_live_quota.json modeled on agy-stdin.json; keep Config::default() unchanged and let the detailed preset use quota's default window=5h (rendering '5h 68% (4h30m)' on Working)

## Why
Exercises both Gemini and 3P families across all 5 TUI/preview mock scenarios, keeps legacy exact-ID replay coverage intact while adding live Antigravity E2E coverage, and avoids churning default-config snapshots

## Alternatives
Replace quota_buckets_and_cost.json in place (loses legacy exact-ID regression coverage); add quota to Config::default() (clutters single-line default bar and churns golden snapshots)
