---
id: D-003
title: Enable supports_dim_parens on SubagentsWidget descriptor
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-3-ux-and-agents-wave-1-phase-2-subagents-widget-and-mocks
created_at: 2026-12-23T21:46:52Z
---

## Choice
Set supports_dim_parens: true on SUBAGENTS_DESCRIPTOR.capabilities in src/widgets/catalog/agent.rs

## Why
SubagentsWidget now emits SpanRole::Paren spans for the (stale) suffix in active_total_stale mode, matching AgentStateWidget, ToolConfirmationWidget, and ModelWidget.
