---
id: D-004
title: Make RenderEvalOptions Clone-only for home_dir override and isolate empty-registry tests
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-5-phase-2-agent-session-and-env-widgets
created_at: 2026-12-12T08:51:01Z
tags: widgets, contract, registry
---

## Choice
Added pub home_dir: Option<String> and with_home_dir() to RenderEvalOptions (deriving Clone instead of Copy), and updated empty-registry custom widget tests in registry.rs and widget_contract_and_mocks.rs to use WidgetRegistry::new().

## Why
String fields cannot derive Copy, and WidgetRegistry::with_builtins() now registers the 17 Phase 2 catalog widgets instead of returning an empty registry.

## Alternatives
Add a lifetime parameter to RenderEvalOptions or keep empty-registry tests on with_builtins() by updating length assertions on every phase.

## Impact
Avoids lifetime churn in Widget::render signatures and keeps Phase 1 custom-widget tests isolated from Phases 2-4 catalog growth.
