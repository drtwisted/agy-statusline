---
id: D-004
title: Track mid-batch unique subagent IDs with 24h DiskCache TTL scoped by conversation_id then session_id
mode: attended
actor: joint
stage: planning
status: active
scope: change:epic-3-ux-and-agents-wave-1-agents-and-icon-fixes
created_at: 2026-12-23T21:25:06Z
---

## Choice
Persist subagents_tracker in DiskCache keyed by conversation_id (falling back to session_id) with 24h rolling TTL, tracking seen batch_ids with batch_total = max(batch_total, batch_ids.len(), payload.len()), folding batch_total into stale when active == 0, and honoring IngestOptions::read_only_cache

## Why
Prevents undercounting when one subagent exits before another spawns mid-batch and guarantees preview/doctor runs never mutate live session state
