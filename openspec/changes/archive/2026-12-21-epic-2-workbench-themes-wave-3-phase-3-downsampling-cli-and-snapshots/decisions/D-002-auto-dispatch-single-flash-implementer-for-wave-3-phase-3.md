---
id: D-002
title: Auto-dispatch single flash implementer for Wave 3 Phase 3
mode: unattended
actor: agent
stage: dispatch
status: active
scope: change:epic-2-workbench-themes-wave-3-phase-3-downsampling-cli-and-snapshots
created_at: 2026-12-21T12:56:41Z
---

## Choice
Dispatch 1 lower-tier self subagent (invoke_subagent Model=flash / Hydrogen High) sequentially for tasks 1.1..1.4 scoped to tests/render_width_color_style.rs, tests/cli_e2e.rs, tests/render_engine_integration.rs, tests/snapshots/render_engine/, and src/config/palettes.rs (only if downsampling exposes a collision)

## Why
Phase 3 has 4 sequential tasks (<= 5) with validated specs/tasks, clean non-overlapping file scope, and no tier override needed
