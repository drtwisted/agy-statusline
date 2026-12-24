---
id: D-001
title: Center-mode literal default with optional directional glyph mirroring
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-5-themes-and-caps-wave-1-caps-and-center-mode
created_at: 2026-12-24T19:54:00Z
---

## Choice
Represent center_mode as CenterMode (off, literal, mirror; also deserializing JSON booleans false->off and true->literal) so literal E..S slot swap is the default active mode and directional glyph mirroring is an opt-in mode

## Why
Gives users exact control over literal symbol swapping by default while offering one-step symmetric reflection for directional Powerline and pill glyphs.
