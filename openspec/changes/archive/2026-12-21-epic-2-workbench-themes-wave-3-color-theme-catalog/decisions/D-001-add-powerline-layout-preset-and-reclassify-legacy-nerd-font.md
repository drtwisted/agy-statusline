---
id: D-001
title: Add powerline Layout preset and reclassify legacy nerd-font as Layout
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-2-workbench-themes-wave-3-color-theme-catalog
created_at: 2026-12-21T12:34:18Z
---

## Choice
Add a new powerline Layout preset powered by Wave 2 universal Nerd Font icons (no hardcoded options.icon) and reclassify legacy nerd-font as ThemeKind::Layout while preserving its ID, nerd-font tag, Powerline separator, and explicit glyph options

## Why
Preserves 100% backward compatibility for CLI preview --preset nerd-font and existing snapshots while allowing both powerline and nerd-font layouts to compose orthogonally with any Color theme
