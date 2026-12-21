---
id: D-003
title: Humanize exact family keys with metadata windows without collapsing sub-buckets
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-2-workbench-themes-wave-1-phase-1-quota-isolation-and-model-dedup
created_at: 2026-12-21T09:36:32Z
---

## Choice
In parse_known_bucket, fall back to bucket.window only when bucket.key.trim() is an exact family name (gemini or 3p, case-insensitive); keep distinct multi-segment metadata-tagged keys (such as 3p_alt or gemini-2.5-pro) as raw key tags.

## Why
Prevents collapsing multiple model- or sub-bucket keys within the same family into identical labels in all/human mode while supporting bare family keys tagged via QuotaBucketPayload::extra.

## Alternatives
Match any key passing bucket_matches_family with extra window metadata, which would make distinct buckets like gemini-2.5-pro and gemini-2.5-flash render identically as Gemini.

## Impact
src/widgets/catalog/budget.rs
