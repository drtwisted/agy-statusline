---
id: D-005
title: Refresh antigravity_live_quota replay snapshots for ModelWidget effort deduplication
mode: unattended
actor: agent
stage: verification
status: active
scope: change:epic-2-workbench-themes-wave-1-phase-1-quota-isolation-and-model-dedup
created_at: 2026-12-21T09:39:24Z
---

## Choice
Update tests/snapshots/replay_smoke/antigravity_live_quota.{status_line,title}.snap in Phase 1 while keeping all 11 legacy replay snapshots and preset snapshots untouched

## Why
antigravity_live_quota.json embeds 'Gemini 4 Hydrogen (Low)' with effort 'low', so Phase 1 effort deduplication removes the redundant '(low)' suffix and requires refreshing those two replay snapshots for full cargo test to pass
