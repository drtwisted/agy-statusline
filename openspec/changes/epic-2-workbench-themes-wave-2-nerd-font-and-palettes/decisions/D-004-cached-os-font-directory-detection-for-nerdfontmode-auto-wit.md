---
id: D-004
title: Cached OS font-directory detection for NerdFontMode::Auto with deterministic test pinning
mode: attended
actor: joint
stage: explore
status: active
scope: change:epic-2-workbench-themes-wave-2-nerd-font-and-palettes
created_at: 2026-12-21T10:20:58Z
---

## Choice
Resolve NerdFontMode::Auto via AGY_STATUSLINE_NERD_FONT env override first, then a bounded (max depth 3, entry cap ~2000) OnceLock-cached filename scan across macOS, Linux/BSD, and Windows font directories matching Nerd Font filenames; inject nerd_font_override and nerd_font_detected on RenderOptions (and nerd_font_detected on CliEnv) so default()/test harnesses resolve Auto -> false deterministically with zero filesystem I/O.

## Why
Avoids slow subprocesses like fc-list within the piped latency budget while keeping all unit and golden snapshot tests 100% deterministic across machines with or without Nerd Fonts installed.
