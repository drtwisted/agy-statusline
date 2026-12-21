---
id: D-003
title: Update TUI mock quota assertions and preserve 3p-* routing check in widget_contract_and_mocks
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-2-workbench-themes-wave-1-phase-2-google-model-mocks-and-snapshots
created_at: 2026-12-21T09:49:37Z
tags: implementation, tests, tui, quota
---

## Choice
Updated MockScenario::Working quota assertions in tests/tui_gallery_inspector_and_interaction.rs and tests/tui_e2e_workbench.rs from 3p-* (68%/72%) to gemini-* (84%/79%), and added an explicit third-party model override check in tests/widget_contract_and_mocks.rs.

## Why
With MockScenario::Working migrated from Claude Opus 4.1 to Gemini Neon, QuotaWidget resolves gemini-5h (84%, 3h15m) and gemini-weekly (79%, 4d) instead of 3p-5h/3p-weekly; updating those TUI assertions aligns them with the new mock baseline while keeping 3p-* routing verified.

## Alternatives
Swapping the TUI test scenario to a custom non-Gemini payload; rejected because those tests exercise live MockScenario::Working behavior in the Workbench.

## Impact
Zero changes to src/tui/ production code or legacy replay fixtures; TUI tests remain coupled to MockScenario::Working defaults.
