---
id: D-003
title: E6 formatter edge-case normalization and precision cap
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-5-phase-1-widget-contract-registry-and-mocks
created_at: 2026-12-12T08:38:18Z
---

## Choice
Normalize -0.0 and rounded-to-zero negatives to unsigned zero, map non-finite floats to '--'/'$--'/'--%', clamp explicit decimals to MAX_FORMAT_DECIMALS (6), and trim trailing '.0' in default Compact mode.

## Why
Guarantees finite, bounded, deterministic E6 formatting without signed-zero artifacts or huge allocations on arbitrary u8 decimal overrides.
