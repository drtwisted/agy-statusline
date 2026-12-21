---
id: D-003
title: Universal Nerd Font capability across all widgets, themes, and TUI interface chrome
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-2-workbench-themes
created_at: 2026-12-21T09:12:32Z
tags: nerd-font, widgets, tui
---

## Choice
Provide global Nerd Font auto-detection with an explicit auto/on/off user setting; supply canonical default Nerd Font icons across built-in widgets so all themes support Nerd Font automatically, and enhance TUI Workbench chrome glyphs when Nerd Font is active.

## Why
Nerd Font icons should enrich every layout/color/compound theme and the TUI editor itself when installed, rather than being siloed in a single separate preset, while retaining clean ASCII/Unicode fallback.

## Alternatives
Keep Nerd Font confined to a single nerd-font preset; ASCII-only TUI chrome.

## Impact
Shapes Wave 2 widget icon resolution and font detection/config, Wave 3 presets, and Wave 4 TUI chrome.
