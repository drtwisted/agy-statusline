---
id: D-003
title: Map BasicColor White and BrightWhite to Ratatui Gray and White while preserving bold/dim
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-8-phase-1-tui-shell-state-and-layout
created_at: 2026-12-12T18:19:51Z
---

## Choice
Map BasicColor::White (ANSI 37) to Color::Gray and BasicColor::BrightWhite (ANSI 97) to Color::White in src/tui/render_bridge.rs, and preserve BOLD/DIM modifiers while mapping fg/bg via downsample_color across all ResolvedColorLevel values (including None -> None).

## Why
Ratatui 0.29 defines ANSI 37 as Color::Gray and ANSI 97 as Color::White (with no LightWhite variant), and the spec requires exact text and bold/dim modifiers alongside ResolvedColorLevel-aware fg/bg downsampling.
