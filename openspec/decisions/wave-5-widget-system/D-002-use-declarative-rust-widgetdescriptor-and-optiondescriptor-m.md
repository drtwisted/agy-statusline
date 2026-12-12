---
id: D-002
title: Use declarative Rust WidgetDescriptor and OptionDescriptor metadata for TUI inspection
mode: attended
actor: human
stage: explore
status: active
scope: change:wave-5-widget-system
created_at: 2026-12-12T08:29:44Z
tags: explore, options, tui-contract
---

## Choice
Each Widget exposes static WidgetDescriptor metadata with typed OptionDescriptor entries (Bool, Enum, MultiSelect, Int, Text, Glyph, Color), supported_hide_conditions, capability flags, and tolerant option parsing

## Why
Lets Wave 8's Property Inspector render live controls and relevant E7 hide checkboxes generically with compile-time safety and zero bespoke per-widget UI code

## Alternatives
Option B: emit JSON Schema strings per widget and interpret JSON Schema dynamically in Wave 8

## Impact
Defines the contract shared by Wave 5 widgets and Wave 8 Inspector
