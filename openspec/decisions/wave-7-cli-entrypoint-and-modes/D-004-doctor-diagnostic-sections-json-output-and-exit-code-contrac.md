---
id: D-004
title: Doctor diagnostic sections, JSON output, and exit code contract
mode: attended
actor: joint
stage: explore
status: active
scope: change:wave-7-cli-entrypoint-and-modes
created_at: 2026-12-12T13:40:45Z
tags: cli, doctor, diagnostics, host
---

## Choice
Implement strictly read-only doctor covering 4 sections (Host, Config, Environment, Render Timing) in human-readable [OK]/[WARN]/[ERR] format plus --json. Surface Wave 4 HostReport diagnostics verbatim (including boolean statusLine misconfiguration, broken command paths, remediation, and 30-failure circuit-breaker hints). Exit 0 on Ok/Warn and exit 1 if any Error exists.

## Why
Reuses Wave 4 host diagnostics and Wave 2 config recovery diagnostics cleanly, supports both interactive troubleshooting and CI automation, and avoids false-positive failures for intentional warnings like a disabled title hook.

## Alternatives
Exiting 1 on warnings as well, or emitting human-only output without --json.
