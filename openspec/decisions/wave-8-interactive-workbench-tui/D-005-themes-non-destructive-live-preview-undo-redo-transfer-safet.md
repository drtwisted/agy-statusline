---
id: D-005
title: Themes non-destructive live preview, undo/redo, transfer safety, and F8 recovery UX
mode: attended
actor: joint
stage: explore
status: active
scope: change:wave-8-interactive-workbench-tui
created_at: 2026-12-12T18:04:54Z
tags: tui, themes, recovery, undo, transfer
---

## Choice
Themes tab renders non-destructive live previews with [PREVIEW: <name>] badge, selectable PresetApplyScope, undoable Apply, and auto-revert on leaving tab; bounded Config undo/redo stack (depth 100); dirty-state quit guard modal; Import/Export modal with Replace/Merge and mandatory v2 custom_command safety confirmation; persistent F8 degraded-config banner with mandatory .corrupt.<timestamp>.bak overwrite confirmation modal on Save

## Why
Prevents accidental data loss, gives instant visual feedback when browsing presets, and honors Wave 2 Safe Config Recovery and import safety guarantees

## Alternatives
Immediate mutation on preset hover/selection; silent overwrite of corrupt configs
