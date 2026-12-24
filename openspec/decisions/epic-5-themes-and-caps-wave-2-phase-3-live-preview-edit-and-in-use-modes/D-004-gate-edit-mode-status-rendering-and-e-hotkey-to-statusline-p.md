---
id: D-004
title: Gate Edit-mode status rendering and e hotkey to StatusLine preview mode
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-5-themes-and-caps-wave-2-phase-3-live-preview-edit-and-in-use-modes
created_at: 2026-12-24T21:16:12Z
---

## Choice
Pass edit_mode = self.preview_edit_mode && matches!(self.preview_dock_mode(), PreviewDockMode::StatusLine { .. }) in refresh_previews and guard 'e' hotkey to StatusLine preview mode

## Why
Ensures WindowTitle's read-only Ref Bar and Title preview stay strictly at edit_mode: false while StatusLine, Themes, and Host tabs toggle cleanly via 'e' or header pill click
