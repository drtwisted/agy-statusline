---
id: D-002
title: Automatic geometric cutout detection and solid-cap classification
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-6-element-shapes-wave-1-surface-and-shape-engine
created_at: 2026-12-27T10:21:02Z
---

## Choice
Detect inward cutout caps automatically from solid glyph directionality and CapSide (inverting fg = outer_bar_bg/palette.bg/Black on bg = widget.bg), and trigger capsule_fill: auto strictly for solid shape caps

## Why
Makes single-symbol ribbons, parallelograms, and paired capsules form complete shapes with zero extra flags while keeping outline/ASCII caps transparent by default
