---
id: D-003
title: Kanagawa Pilled inherits palette.surface (#2a2a37)
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-6-element-shapes-wave-2-phase-2-surface-presets-and-snapshots
created_at: 2026-12-27T13:06:30Z
---

## Choice
Drop hardcoded #363646 widget.bg on kanagawa-pilled so it inherits palette_kanagawa_wave().surface (#2a2a37), update its description from SumiInk4 to elevated surface pills, and update its two golden snapshots (54;54;70 -> 42;42;55) without altering src/config/palettes.rs.

## Why
The normative spec requires all five pilled presets to omit widget.bg and render with their palette's surface; Wave 1 already defines KANAGAWA_WAVE.surface as #2a2a37 (SumiInk3) and surface_alt as #363646 (SumiInk4).
