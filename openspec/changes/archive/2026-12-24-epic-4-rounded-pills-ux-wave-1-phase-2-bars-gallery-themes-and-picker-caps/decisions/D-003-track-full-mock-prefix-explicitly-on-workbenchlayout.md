---
id: D-003
title: Track full Mock prefix explicitly on WorkbenchLayout
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-4-rounded-pills-ux-wave-1-phase-2-bars-gallery-themes-and-picker-caps
created_at: 2026-12-24T10:44:01Z
---

## Choice
Add pub(crate) mock_has_prefix: bool on WorkbenchLayout instead of inferring full Mock layout from mock_prev_rect.width >= 2

## Why
Both full 22-col Mock and compact Mock now use 1-col arrows and can reach 14-col badge width, so an explicit flag keeps bottom_header_title_rect and bottom_header_mock_prefix_rect unambiguous.
