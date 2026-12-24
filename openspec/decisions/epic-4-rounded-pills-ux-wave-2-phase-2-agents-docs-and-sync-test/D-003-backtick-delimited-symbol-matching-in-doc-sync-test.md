---
id: D-003
title: Backtick-delimited symbol matching in doc-sync test
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-4-rounded-pills-ux-wave-2-phase-2-agents-docs-and-sync-test
created_at: 2026-12-24T19:08:22Z
---

## Choice
Match backticked tokens (`{helper}`) in docs_stay_synced_with_public_tui_design_system_helpers

## Why
Prevents substring false positives such as rounded_block matching rounded_block_plain or soft_pill_spans matching soft_pill_spans_on_bg
