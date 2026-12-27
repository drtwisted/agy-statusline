---
id: D-004
title: Chained Powerline NF-off renders alternating color blocks
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-6-element-shapes-wave-2-phase-2-surface-presets-and-snapshots
created_at: 2026-12-27T13:06:31Z
---

## Choice
Update tests/cli_e2e.rs and tests/render_width_color_style.rs to assert zero PUA codepoints and alternating surface backgrounds for chained powerline/kanagawa-powerline under Nerd Font Off, and chained U+E0B0 without legacy U+E0B1 under Nerd Font On.

## Why
Wave 1 resolve_chained_boundary returns None for solid PUA transitions between distinct adjacent backgrounds under Nerd Font Off to render clean alternating color blocks rather than thin dividers.
