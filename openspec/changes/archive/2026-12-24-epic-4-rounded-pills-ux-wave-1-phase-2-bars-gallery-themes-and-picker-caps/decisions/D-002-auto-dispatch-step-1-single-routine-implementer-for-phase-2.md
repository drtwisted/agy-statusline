---
id: D-002
title: Auto-dispatch Step 1 single routine implementer for Phase 2
mode: unattended
actor: agent
stage: dispatch
status: active
scope: change:epic-4-rounded-pills-ux-wave-1-phase-2-bars-gallery-themes-and-picker-caps
created_at: 2026-12-24T10:38:49Z
---

## Choice
Single self implementer on Gemini Helium (High) (band: routine, source: exact) for sequential tasks 1.1..2.1

## Why
Phase 2 has 5 sequential tasks applying settled Phase 1 primitives (soft_pill_spans, soft_pill_width, selected_row_line) across layout.rs, chrome.rs, gallery.rs, color_picker.rs, themes.rs, and integration tests. Running a single implementer avoids Cargo target-dir lock contention while staying within the <=5 task rule and auto-dispatchable routine band.
