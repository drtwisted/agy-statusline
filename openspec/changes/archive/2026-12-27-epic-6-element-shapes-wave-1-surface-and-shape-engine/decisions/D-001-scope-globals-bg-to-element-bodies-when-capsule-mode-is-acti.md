---
id: D-001
title: Scope globals.bg to element bodies when capsule mode is active
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-6-element-shapes-wave-1-surface-and-shape-engine
created_at: 2026-12-27T10:21:02Z
---

## Choice
Reuse globals.bg as the explicit global element surface override when capsule mode is active (capsule_fill == on, or auto with solid caps), keeping separators on outer_bar_bg while preserving legacy non-capped globals.bg full-bar behavior

## Why
Avoids duplicate global background controls in Settings while preventing separator bg bleed in capped layouts and preserving high-contrast pixel compatibility
