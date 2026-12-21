---
id: D-003
title: Full 1-cell BMP PUA Nerd Font TUI chrome with ASCII fallback plus Settings and Welcome controls
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux
created_at: 2026-12-21T13:15:21Z
---

## Choice
Create centralized src/tui/icons.rs (TuiIcons::for_nerd_font) using strictly 1-cell BMP PUA glyphs across tabs, search, checkboxes, swatches, and host status badges with clean ASCII fallbacks when off, and expose Nerd Font (Auto/On/Off) and Theme BG (Transparent/Solid) in Settings and Welcome

## Why
Delivers cohesive Nerd Font polish across both status bars and TUI chrome without double-width astral glyph box drift, while staying 100% deterministic in default headless tests
