---
id: D-002
title: ThemePalette semantic style cascade across SpanRole, Severity, and widget/category accents
mode: attended
actor: joint
stage: explore
status: active
scope: change:epic-2-workbench-themes-wave-2-nerd-font-and-palettes
created_at: 2026-12-21T10:20:58Z
---

## Choice
Resolve fg as instance.fg -> inherit_colors -> span.fg_hint -> ThemePalette (Muted/Paren use palette.muted; Label uses palette.muted then accent; Icon/Value/Normal check non-Normal segment.severity then widgets[id] then categories[category.id] then palette.fg) -> globals.fg; resolve bg as instance.bg -> inherit_colors -> (use_theme_bg ? palette.bg : None) -> globals.bg; resolve separator fg via palette.separator -> palette.muted -> palette.fg -> globals.fg; introduce SpanStyleContext while preserving existing resolve_span_style callers.

## Why
Keeps labels and parens subordinate so widget icons, primary values, and dynamic severity escalations (info, success, warning, critical) stand out clearly while honoring explicit per-instance overrides first.
