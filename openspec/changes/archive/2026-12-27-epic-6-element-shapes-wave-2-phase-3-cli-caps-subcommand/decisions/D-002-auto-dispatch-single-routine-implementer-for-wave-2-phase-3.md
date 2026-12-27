---
id: D-002
title: Auto-dispatch single routine implementer for Wave 2 Phase 3
mode: unattended
actor: agent
stage: dispatch
status: active
scope: change:epic-6-element-shapes-wave-2-phase-3-cli-caps-subcommand
created_at: 2026-12-27T13:09:57Z
---

## Choice
Dispatch 1 self implementer (tasks 1.1-1.4) on band=routine, model=Gemini Helium (High) (source=exact)

## Why
Wave 2 Phase 3 has 4 sequential CLI subcommand and E2E test tasks with settled contracts in src/cli/caps_cmd.rs + src/cli/mod.rs + tests/cli_caps.rs, strict OpenSpec validation passing, and routine band requires_confirmation=false.
