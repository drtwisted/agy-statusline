---
id: D-003
title: Catppuccin Latte official darker accents for >= 3.0:1 WCAG contrast
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-2-workbench-themes-wave-3-phase-1-color-theme-palettes
created_at: 2026-12-21T12:45:06Z
---

## Choice
Use official Catppuccin Latte Blue (#1e66f5) for info, Teal (#179299) for success/git_status, and Maroon (#e64553) for warning/quota instead of Sky (#04a5e5, 2.47:1), Green (#40a02b, 2.96:1), Yellow (#df8e1d, 2.31:1), and Peach (#fe640b, 2.64:1) on Latte Base (#eff1f5).

## Why
Canonical Sky, Green, Yellow, and Peach tokens in Catppuccin Latte fall below the 3.0:1 WCAG truecolor contrast floor against #eff1f5; selecting Blue (4.34:1), Teal (3.31:1), and Maroon (3.48:1) from the same official Catppuccin Latte palette satisfies >= 3.0:1 contrast while preserving semantic distinction.
