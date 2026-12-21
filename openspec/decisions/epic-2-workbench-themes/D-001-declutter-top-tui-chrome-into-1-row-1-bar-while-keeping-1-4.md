---
id: D-001
title: Declutter top TUI chrome into 1-row [1] bar while keeping [1]-[4] prefixes
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-2-workbench-themes
created_at: 2026-12-21T09:12:31Z
tags: tui, chrome, ux
---

## Choice
Collapse top chrome to a single [1] navigation bar, preserve [1]-[4] numeric section focus prefixes, drop debug breakpoint text from pane titles, and move Mock scenario cycling, staged preview badges, and Title preview into the [4] Live Preview dock.

## Why
Eliminates the 4-row top header collision and bracket soup while preserving fast 1-4 keyboard section orientation and grouping all preview controls with the preview dock.

## Alternatives
2-row top header keeping Mock strip at top; dropping [1]-[4] numeric prefixes entirely.

## Impact
Shapes Wave 4 TUI layout geometry, hit-testing, chrome rendering, and TUI E2E tests.
