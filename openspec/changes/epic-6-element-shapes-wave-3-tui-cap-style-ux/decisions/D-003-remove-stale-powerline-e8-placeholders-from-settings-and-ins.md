---
id: D-003
title: Remove stale Powerline E8 placeholders from Settings and Inspector
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-6-element-shapes-wave-3-tui-cap-style-ux
created_at: 2026-12-27T18:24:08Z
---

## Choice
Remove the read-only Powerline (E8) v2 placeholder rows from src/tui/settings.rs and src/tui/inspector.rs while retaining Gradient (E4) and Custom Command (D4)

## Why
Chained Powerline is now live through Element Shape and Cap Join controls, so a Coming in v2 placeholder would mislead users.
