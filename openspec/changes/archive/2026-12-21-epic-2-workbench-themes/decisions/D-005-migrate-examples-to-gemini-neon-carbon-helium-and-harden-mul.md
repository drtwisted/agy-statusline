---
id: D-005
title: Migrate examples to Gemini Neon/Carbon/Helium and harden multi-instance quota + hook diagnostics
mode: attended
actor: joint
stage: explore
status: active
scope: change:epic-2-workbench-themes
created_at: 2026-12-21T09:12:32Z
tags: models, quota, host, mocks
---

## Choice
Update MockScenario examples, preview payloads, and snapshots to Google Gemini Neon, Carbon, and Helium (with duplicate effort-suffix suppression in ModelWidget), harden QuotaWidget 5h/weekly bucket classification so 5h never falls back to weekly buckets, add stale hook binary detection in Host/doctor, and add Inspector widget duplication.

## Why
Reflects current Google Antigravity models instead of Anthropic/legacy 2.5 names and eliminates both payload-matching and stale-hook-binary causes of two quota widgets rendering weekly limits.

## Alternatives
Use legacy Gemini 2.5 names; leave QuotaWidget window fallback unguarded.

## Impact
Defines Wave 1 scope across widgets, mocks, host diagnostics, Inspector UX, and snapshots.
