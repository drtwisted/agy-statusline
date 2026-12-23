---
id: D-003
title: Update mocks struct literals and passive-widget demand test for subagents_tracker
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-3-ux-and-agents-wave-1-phase-1-subagents-session-tracker
created_at: 2026-12-23T21:35:58Z
---

## Choice
Initialize subagents_tracker: None in src/widgets/mocks.rs and exclude widget_ids::SUBAGENTS from passive_widgets in tests/widgets_agent_session_env.rs while leaving SubagentsWidget::demand to Phase 2

## Why
Required for compilation and accurate DataDemand::from_config testing without mutating SubagentsWidget behavior owned by Phase 2; note registry_demand_matches_data_demand_from_config_across_all_33_widgets_and_options in tests/widgets_git_layout_and_catalog.rs remains failing until Phase 2 updates SubagentsWidget::demand
