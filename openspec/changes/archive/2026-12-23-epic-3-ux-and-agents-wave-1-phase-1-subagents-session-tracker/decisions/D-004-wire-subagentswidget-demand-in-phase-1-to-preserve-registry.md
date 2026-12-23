---
id: D-004
title: Wire SubagentsWidget::demand in Phase 1 to preserve registry-demand parity
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-3-ux-and-agents-wave-1-phase-1-subagents-session-tracker
created_at: 2026-12-23T21:36:34Z
---

## Choice
Implement SubagentsWidget::demand returning subagents_tracker = true in src/widgets/catalog/agent.rs while keeping render and mode changes in Phase 2

## Why
Maintains the workspace-wide invariant that WidgetRegistry::demand_for_config equals DataDemand::from_config across all 33 widgets so full cargo test passes in Phase 1
