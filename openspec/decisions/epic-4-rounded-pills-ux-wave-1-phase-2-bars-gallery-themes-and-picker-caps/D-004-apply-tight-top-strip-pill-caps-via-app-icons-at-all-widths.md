---
id: D-004
title: Apply tight top-strip pill caps via app.icons() at all widths
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-4-rounded-pills-ux-wave-1-phase-2-bars-gallery-themes-and-picker-caps
created_at: 2026-12-24T10:44:01Z
---

## Choice
Pass badge_icons (app.icons()) to soft_pill_spans for 1 focus pill, active tab, and open Settings pill while keeping icons (show_tab_icons) for tab/Settings icon prefixes

## Why
Tight label + 2 caps add zero width, so all viewports 160x45..40x12 get tight rounded caps under NerdFontMode::On while tab icon prefixes still collapse below 84 cols.
