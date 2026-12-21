---
id: D-006
title: Dependency-ordered four-wave epic decomposition under epic-2-workbench-themes
mode: unattended
actor: agent
stage: planning
status: active
scope: change:epic-2-workbench-themes
created_at: 2026-12-21T09:13:03Z
tags: architecture, waves, planning
---

## Choice
Decompose epic-2-workbench-themes into four sequential waves: Wave 1 (quota-and-models), Wave 2 (nerd-font-and-palettes), Wave 3 (color-theme-catalog), and Wave 4 (tui-chrome-and-themes-ux), preserving schemaVersion: 1 backward compatibility throughout.

## Why
Fixes active quota/model correctness first so downstream snapshots use Gemini Neon/Carbon/Helium, builds schema/palette/Nerd Font primitives second, populates the 3-kind theme catalog third, and integrates TUI top-chrome decluttering, Nerd Font UI glyphs, and 3-kind [Themes] browsing last without rework.

## Alternatives
Monolithic 2-wave split combining schema + 16 palettes + TUI overhaul; TUI chrome first before Nerd Font and 3-kind theme contracts exist.

## Impact
Establishes clean wave handoff contracts and strict per-wave verification boundaries.
