---
id: D-002
title: Piped execution deadline (1,500ms) and stdin read cap (1 MiB)
mode: attended
actor: joint
stage: explore
status: active
scope: change:wave-7-cli-entrypoint-and-modes
created_at: 2026-12-12T13:40:44Z
tags: cli, deadline, circuit-breaker, safeguard
---

## Choice
Enforce a 1,500ms hard wall-clock deadline across piped statusLine and --title execution via a dedicated worker thread (mpsc::recv_timeout, zero async runtime), a 1 MiB stdin read cap, and clamping Wave 3 git_timeout to remaining deadline budget. On overrun, emit safe fallback output and exit 0.

## Why
Provides a 3.3x safety margin below Antigravity CLI's 5-second hard timeout without adding async runtime cold-start overhead, while ensuring hung stdin or slow disks never trigger agy's 30-failure circuit breaker.

## Alternatives
Relying solely on Wave 3's 400ms per-Git-command timeout or raising the cap to 2,000ms.
