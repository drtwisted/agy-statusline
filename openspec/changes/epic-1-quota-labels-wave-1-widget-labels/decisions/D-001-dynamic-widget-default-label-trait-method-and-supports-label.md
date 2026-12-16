---
id: D-001
title: Dynamic Widget::default_label trait method and supports_label capability
mode: attended
actor: joint
stage: explore
status: active
scope: change:epic-1-quota-labels-wave-1-widget-labels
created_at: 2026-12-16T19:27:12Z
tags: widget-contract, labels, wave-1
---

## Choice
Add fn default_label(&self, _instance: &WidgetInstance) -> &'static str { "" } on Widget, pub supports_label: bool on WidgetCapabilities, and a shared label resolution helper implementing instance.label -> instance.options["label"] -> default_label(instance) (suppressed under effective raw).

## Why
Both Wave 1 (tokens mode-dependent defaults) and Wave 2 (quota window-dependent defaults) require instance-aware default labels, and the TUI Inspector needs the exact same source of truth to display defaults and distinguish explicit empty overrides from defaults.

## Alternatives
Static default_label field on WidgetDescriptor (cannot vary by instance options like tokens mode or quota window); ad-hoc per-widget default resolution (duplicates precedence and breaks Inspector awareness).

## Impact
Phase 1 adds the trait method, capability flag, and shared helper; Phase 2 and Wave 2 implement default_label cleanly.
