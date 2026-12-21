---
id: D-002
title: Migrate all 5 MockScenarios to Gemini Neon, Carbon, and Helium (1M ctx) while pinning legacy fixtures
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-2-workbench-themes-wave-1-quota-and-models
created_at: 2026-12-21T09:25:10Z
tags: wave-1, mocks, snapshots
---

## Choice
Assign Idle -> Gemini Helium (low), Working -> Gemini Neon (high), ToolConfirm -> Gemini Carbon (medium), HighContext -> Gemini Neon (xhigh, 88.4%), Error -> Gemini Carbon (high, 98.2%) all with 1_048_576 context windows and tuned gemini-5h quota headroom for Warning/Critical states; keep the 11 legacy replay fixtures in tests/fixtures/payloads/ pinned untouched and keep dedicated 3p-* quota unit tests.

## Why
Aligns every TUI preview and CLI preset snapshot with Google Gemini Neon/Carbon/Helium without breaking backward-compatible replay regression fixtures or 3p-* quota family coverage.

## Alternatives
Also rewrite legacy replay fixtures in tests/fixtures/payloads/ (would churn unrelated Wave 1 replay snapshots and lose legacy coverage).

## Impact
Updates src/widgets/mocks.rs, mock-based unit tests, and tests/snapshots/render_engine/preset_* in Wave 1 Phase 2.
