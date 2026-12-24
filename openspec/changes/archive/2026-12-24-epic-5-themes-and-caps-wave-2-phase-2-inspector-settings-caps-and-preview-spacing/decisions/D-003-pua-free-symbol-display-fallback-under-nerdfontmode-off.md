---
id: D-003
title: PUA-free symbol display fallback under NerdFontMode::Off
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-5-themes-and-caps-wave-2-phase-2-inspector-settings-caps-and-preview-spacing
created_at: 2026-12-24T20:57:15Z
---

## Choice
Reuse crate::render::degrade_separator_for_nerd_font_off in format_symbol_display, falling back to "(NF)" when the degraded string is empty

## Why
src/render/ exports degrade_separator_for_nerd_font_off (not resolve_cap_glyph); solid Powerline PUA caps degrade to empty, so falling back to "(NF)" preserves legibility while guaranteeing zero BMP PUA codepoints in Inspector and Settings rows
