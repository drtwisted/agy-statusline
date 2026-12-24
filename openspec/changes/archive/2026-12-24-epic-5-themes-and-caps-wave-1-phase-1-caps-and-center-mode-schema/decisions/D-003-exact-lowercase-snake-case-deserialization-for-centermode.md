---
id: D-003
title: Exact lowercase snake_case deserialization for CenterMode
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-5-themes-and-caps-wave-1-phase-1-caps-and-center-mode-schema
created_at: 2026-12-24T19:59:28Z
---

## Choice
Match CenterMode strings strictly as lowercase "off", "literal", and "mirror" alongside JSON booleans false -> Off and true -> Literal

## Why
Matches all other serde(rename_all = "snake_case") enums in src/config/schema.rs (ColorLevel, MergeMode, NumberFormatMode, HideCondition, NerdFontMode) and rejects ambiguous uppercase/synonym inputs cleanly
