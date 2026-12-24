---
id: D-002
title: Pre-Step 1 auto-dispatch for Wave 2 Phase 3
mode: unattended
actor: agent
stage: dispatch
status: active
scope: change:epic-5-themes-and-caps-wave-2-phase-3-live-preview-edit-and-in-use-modes
created_at: 2026-12-24T21:06:38Z
---

## Choice
Single sequential self implementer on band complex_high -> Gemini Neon (High) (source: exact)

## Why
Phase 3 passed strict validation, spans coupled render-layout and TUI modules (src/render/pipeline.rs, src/render/layout.rs, src/tui/{app,layout,chrome,input,interaction}.rs, tests/tui_*.rs) with Stage 2/3 overflow and header compaction coupling, and resolves to an auto-dispatchable non-ceiling band.
