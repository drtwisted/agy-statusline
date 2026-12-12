---
id: D-005
title: Bounded 4 MiB stdin import cap and degraded merge guard
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-7-phase-2-host-and-config-subcommands
created_at: 2026-12-12T15:37:56Z
---

## Choice
Cap import - stdin reads at 4 MiB and refuse --merge over a degraded config unless --overwrite-corrupt is set (in which case merge onto Config::default() before backing up)

## Why
Prevents unbounded memory growth from oversized stdin payloads and ensures corrupt configs are never silently discarded or merged without explicit --overwrite-corrupt confirmation
