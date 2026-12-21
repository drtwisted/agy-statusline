---
id: D-004
title: Preserve live agy-stdin.json fields in sanitized antigravity_live_quota.json fixture
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-1-quota-labels-wave-2-phase-2-mocks-fixtures-presets-and-e2e
created_at: 2026-12-18T21:19:06Z
tags: fixtures, replay, cli
---

## Choice
Retained empty session_id/conversation_id, lowercase agent_state idle, sandbox object, vim object, and gemini-5h reset_in_seconds: 0 while replacing email, cwd/workspace, and transcript_path with repo-canonical values.

## Why
Keeps replay_smoke and cli_e2e exercising authentic Antigravity live payload quirks (such as 0s countdown on active 5h bucket) without leaking PII or host paths.

## Alternatives
Synthesizing non-zero session IDs and reset_in_seconds values.

## Impact
tests/fixtures/payloads/antigravity_live_quota.json, tests/cli_e2e.rs
