---
id: D-001
title: ThemePalette, use_theme_bg, NerdFontMode, and ThemeKind schema with kind-aware apply_preset
mode: attended
actor: joint
stage: explore
status: active
scope: change:epic-2-workbench-themes-wave-2-nerd-font-and-palettes
created_at: 2026-12-21T10:20:58Z
---

## Choice
Add nerd_font (auto|on|off, default auto), use_theme_bg (bool, default false), and palette (Option<ThemePalette> with fg, bg, muted, separator, info, success, warning, critical, categories, widgets) to GlobalConfig under schemaVersion 1; add ThemeKind (layout|color|compound, defaulting omitted user-preset kind to compound) to Preset and make default apply_preset kind-aware.

## Why
Separating globals.use_theme_bg from palette.bg lets every Color theme carry its authentic surface background for swatches and opt-in fills while preserving transparent-vs-filled preference across theme switches; keeping nerd_font on GlobalConfig parallels color_level and preserves standalone config portability.
