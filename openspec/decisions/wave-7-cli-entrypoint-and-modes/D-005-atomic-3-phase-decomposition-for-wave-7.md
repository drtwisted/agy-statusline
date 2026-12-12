---
id: D-005
title: Atomic 3-phase decomposition for Wave 7
mode: attended
actor: joint
stage: planning
status: active
scope: change:wave-7-cli-entrypoint-and-modes
created_at: 2026-12-12T13:40:45Z
tags: planning, decomposition, phases
---

## Choice
Decompose wave-7-cli-entrypoint-and-modes into 3 sequential implementation phases: wave-7-phase-1-cli-routing-piped-render-and-safeguards, wave-7-phase-2-host-and-config-subcommands, and wave-7-phase-3-preview-doctor-and-e2e-verification.

## Why
Delivers end-to-end live piped statusLine/--title rendering and safeguards first, then wires stateful host/config subcommands (install/uninstall/export/import), then completes diagnostic/preview tooling and full binary E2E + cold-start verification.

## Alternatives
Single monolithic Wave 7 phase or splitting every subcommand into its own micro-phase.
