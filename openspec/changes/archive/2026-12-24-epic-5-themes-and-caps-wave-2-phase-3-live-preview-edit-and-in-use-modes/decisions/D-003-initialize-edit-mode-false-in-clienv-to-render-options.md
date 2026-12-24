---
id: D-003
title: Initialize edit_mode: false in CliEnv::to_render_options
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-5-themes-and-caps-wave-2-phase-3-live-preview-edit-and-in-use-modes
created_at: 2026-12-24T21:16:12Z
---

## Choice
Add edit_mode: false to the exhaustive RenderOptions literal in src/cli/mod.rs

## Why
Adding pub edit_mode: bool to RenderOptions requires updating the single non-pipeline struct literal in CliEnv::to_render_options while guaranteeing piped CLI invocations stay strictly in In-Use mode
