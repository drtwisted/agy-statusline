---
id: D-004
title: Wave 2 three-phase atomic decomposition
mode: unattended
actor: agent
stage: planning
status: active
scope: change:epic-6-element-shapes-wave-2-cap-presets-and-cli
created_at: 2026-12-27T11:46:56Z
---

## Choice
Decompose Wave 2 into phase-1-cap-shape-recipe-catalog, phase-2-surface-presets-and-snapshots, and phase-3-cli-caps-subcommand

## Why
Isolates the pure cap-shape recipe catalog (reused by CLI and Wave 3 TUI), built-in preset refactoring + golden snapshots, and top-level CLI caps subcommand into three independently testable phases.
