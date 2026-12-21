---
id: D-002
title: Orthogonal three-kind theme model (layout, color, compound) with per-widget ThemePalette
mode: attended
actor: joint
stage: explore
status: active
scope: change:epic-2-workbench-themes
created_at: 2026-12-21T09:12:31Z
tags: themes, palette, schema, render
---

## Choice
Classify presets/themes into ThemeKind::{Layout, Color, Compound} and store an optional ThemePalette in GlobalConfig supporting base/muted/separator roles, severity overrides, and per-category/per-widget accent colors below explicit WidgetInstance overrides.

## Why
Allows Layout themes and Color themes to compose non-destructively, gives different widgets distinct harmonious theme colors automatically (including newly added Gallery widgets), and supports Compound presets that bundle both.

## Alternatives
Flat monochrome global fg/bg only; destructive per-widget color baking on preset apply.

## Impact
Drives Wave 2 schema, preset composition, and style resolution cascade, plus Wave 3 catalog and Wave 4 [Themes] browser.
