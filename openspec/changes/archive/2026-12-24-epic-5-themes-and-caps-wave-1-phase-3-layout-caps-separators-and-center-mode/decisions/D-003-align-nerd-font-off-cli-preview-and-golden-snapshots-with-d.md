---
id: D-003
title: Align Nerd Font Off CLI preview and golden snapshots with D-004 PUA separator degradation
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-5-themes-and-caps-wave-1-phase-3-layout-caps-separators-and-center-mode
created_at: 2026-12-24T20:10:48Z
---

## Choice
Update powerline/nerd-font/kanagawa-powerline Nerd Font Off golden snapshots to expect degraded '│' and verify both AGY_STATUSLINE_NERD_FONT=0 ('│') and AGY_STATUSLINE_NERD_FONT=1 ('\u{e0b1}') in tests/cli_e2e.rs

## Why
StandardSeparatorRenderer now enforces Wave 1 D-004 deterministic PUA degradation (\u{e0b1} -> '│') when nerd_font == false; legacy snapshots and cli_e2e ran under AGY_STATUSLINE_NERD_FONT=0 / RenderOptions::default() and previously leaked raw \u{e0b1}
