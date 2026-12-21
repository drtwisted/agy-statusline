---
id: D-003
title: Read-only canonical path and metadata stale-hook detection in diagnose_host with one-action refresh
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-2-workbench-themes-wave-1-quota-and-models
created_at: 2026-12-21T09:25:10Z
tags: wave-1, host, doctor
---

## Choice
In diagnose_host, compare fs::canonicalize of each owned agy-statusline hook executable against fs::canonicalize(env.current_exe) (plus mtime/size metadata context) without spawning subprocesses, emitting Warn hook.command_stale when they differ; provide one-action hook refresh in [Host: agy] targeting current_exe via CommandStrategy::AbsolutePath when PATH resolves to a different binary.

## Why
Preserves diagnose_host's strict zero-subprocess read-only guarantee and fast TUI startup, avoids breaking dummy test scripts, and catches stale same-semver (0.2.0) local rebuilds that --version alone would miss.

## Alternatives
Spawn <hook_exe> --version with a 250ms timeout inside diagnose_host (adds subprocess latency, risks sandbox/test-script noise, and misses same-semver local rebuilds).

## Impact
Updates src/host/doctor.rs, src/host/mod.rs, src/tui/host_tab.rs, and host diagnostics tests in Wave 1 Phase 3.
