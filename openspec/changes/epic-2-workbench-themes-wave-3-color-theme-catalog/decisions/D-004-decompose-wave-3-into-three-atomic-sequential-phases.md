---
id: D-004
title: Decompose Wave 3 into three atomic sequential phases
mode: unattended
actor: agent
stage: planning
status: active
scope: change:epic-2-workbench-themes-wave-3-color-theme-catalog
created_at: 2026-12-21T12:34:19Z
---

## Choice
Split epic-2-workbench-themes-wave-3-color-theme-catalog into phase-1-color-theme-palettes (16 canonical Color themes in src/config/palettes.rs + contrast/uniqueness unit tests), phase-2-layouts-compounds-and-catalog (powerline Layout, nerd-font Layout reclassification, 3 Compound showcases, deterministic 26-preset catalog ordering, and caller/TUI test updates), and phase-3-downsampling-cli-and-snapshots (multi-color-level Truecolor/Ansi256/Basic16/None legibility verification, CLI preview --preset E2E coverage, and curated golden snapshots)

## Why
Separates canonical hex palette authoring from catalog/caller integration and multi-color-level/snapshot verification so each phase stays small, cleanly scoped, and independently testable
