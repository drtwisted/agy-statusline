---
id: D-003
title: Cap slot operation order and degraded solid-PUA styling
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-5-themes-and-caps-wave-1-phase-2-cap-styling-and-nerd-font-fallback
created_at: 2026-12-24T20:04:27Z
---

## Choice
Run sanitize -> mirror (when enabled) -> degrade (when Nerd Font is off) in resolve_cap_for_slot, and style degraded caps containing solid PUA glyphs with widget.fg/bg (bold: false, dim: false) when widget.bg is distinct from outer_bar_bg; export resolve_cap_style_for_fg as a shared const fn.

## Why
Preserves the exact thin PUA separator mapping table without double-flipping U+E0B9/U+E0BB, ensures degraded solid PUA caps render as seamless padded pill rectangles instead of outer_bar_bg holes, and avoids duplicating pill-blend precedence between resolve_cap_style and resolve_cap_for_slot.
