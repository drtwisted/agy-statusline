---
id: D-002
title: Model widget icon option as three explicit states in Inspector
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-3-ux-and-agents
created_at: 2026-12-23T21:17:28Z
---

## Choice
Three explicit states: Default (omitted key, uses Nerd Font icon when enabled), None (explicit empty string rendering nothing), and Custom glyph

## Why
Fixes bug where selecting (none) removed the icon key and unexpectedly fell back to the default Nerd Font symbol
