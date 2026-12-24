---
id: D-002
title: Preserve canonical RGB shadow with 5-unit default and Shift 1-unit fine HSL steps
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-3-ux-and-agents-wave-3-visual-color-picker
created_at: 2026-12-24T08:24:17Z
---

## Choice
Store canonical (r, g, b) alongside editable (h, s, l) so reopening an existing #RRGGBB incurs zero round-trip drift until H/S/L is mutated; step ±5° Hue / ±5% S & L by default and ±1° / ±1% fine with Shift

## Why
Balances fast keyboard traversal of the 2D SxL canvas and Hue bar with exact 1-unit precision and lossless round-tripping of user hex values
