---
id: D-006
title: Atomic 5-phase decomposition for Wave 8 interactive workbench TUI
mode: attended
actor: joint
stage: planning
status: active
scope: change:wave-8-interactive-workbench-tui
created_at: 2026-12-12T18:04:54Z
tags: planning, phases, wave-8
---

## Choice
Decompose wave-8-interactive-workbench-tui into 5 sequential phases: phase-1 (TUI shell, state, layout, live preview), phase-2 (gallery, inspector, click-activate/place/swap, vim/number-key navigation), phase-3 (dedicated Settings window & workbench/global prefs), phase-4 (Welcome window, Themes tab, Host tab, Import/Export & recovery/quit/help modals), phase-5 (end-to-end headless TestBackend verification & terminal-isolation polish)

## Why
Separates the dedicated Settings window into its own cohesive phase as requested and keeps every phase small, reviewable, and independently testable via Ratatui TestBackend

## Alternatives
4-phase decomposition folding Settings into Phase 2/3
