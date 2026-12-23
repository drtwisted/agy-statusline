---
id: D-001
title: Track subagents active/total/stale via per-session DiskCache
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-3-ux-and-agents
created_at: 2026-12-23T21:17:27Z
---

## Choice
Per-session DiskCache tracker holding batch total until active reaches 0 then folding total into stale, with payload-only fallback when no session or conversation ID is present

## Why
Resolves GitHub issue #1 cleanly across stateless statusline invocations while degrading safely when session identifiers are absent
