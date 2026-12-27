---
id: D-001
title: Auto capsule surface with explicit fill mode control
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-6-element-shapes
created_at: 2026-12-27T09:52:43Z
---

## Choice
Merge auto capsule surface (palette.surface + element_bg fallback when solid caps active) with explicit Capsule Fill mode (auto | on | off), while fixing separator bg bleed and use_theme_bg precedence

## Why
Caps should form complete element shapes out of the box on any layout, color theme, or newly added widget, while still allowing users to force surface fill on or opt out completely
