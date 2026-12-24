---
id: D-004
title: Three-phase atomic decomposition for Wave 2
mode: attended
actor: joint
stage: planning
status: active
scope: change:epic-5-themes-and-caps-wave-2-pickers-and-preview-ux
created_at: 2026-12-24T20:20:49Z
---

## Choice
Split Wave 2 into Phase 1 (reusable Symbol Picker modal), Phase 2 (Inspector/Settings wiring for Symbol Picker, caps/center_mode, and Inspector preview breathing room), and Phase 3 (RenderOptions::edit_mode + Live Preview Edit vs In-Use modes & E2E verification)

## Why
Separates the standalone modal widget, Inspector/Settings form integration, and Live Preview rendering/interaction modes into independently testable TUI phases.
