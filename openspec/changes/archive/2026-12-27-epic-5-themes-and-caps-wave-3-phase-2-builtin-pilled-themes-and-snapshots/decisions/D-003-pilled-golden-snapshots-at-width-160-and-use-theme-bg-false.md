---
id: D-003
title: Pilled golden snapshots at width 160 and use_theme_bg=false pill surface assertions
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-5-themes-and-caps-wave-3-phase-2-builtin-pilled-themes-and-snapshots
created_at: 2026-12-27T09:11:48Z
---

## Choice
Snapshot the 5 pilled themes (Nerd Font On and Off) at width 160 under home_dir=/Users/dev, and verify explicit widget.bg pills stay painted while gaps remain transparent under use_theme_bg=false.

## Why
At width 100 with non-matching home_dir=/Users/dev, Working only fits 2 widgets and drops right-side capsules needed to lock center-pilled mirrored caps and flex_spacer gaps. Explicit widget.bg pills intentionally retain surface color on transparent bars (use_theme_bg=false) per Wave 1 auto pill-blend behavior.
