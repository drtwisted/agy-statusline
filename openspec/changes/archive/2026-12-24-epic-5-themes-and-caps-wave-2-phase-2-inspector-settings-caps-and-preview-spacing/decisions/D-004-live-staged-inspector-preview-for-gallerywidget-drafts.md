---
id: D-004
title: Live staged Inspector preview for GalleryWidget drafts
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-5-themes-and-caps-wave-2-phase-2-inspector-settings-caps-and-preview-spacing
created_at: 2026-12-24T20:57:16Z
---

## Choice
Add WorkbenchApp::effective_inspected_instance() overlaying active Symbol Picker and Color Picker staged edits onto GalleryWidget draft instances alongside effective_preview_config() for placed widgets

## Why
effective_preview_config() only covers placed StatusLineWidget and TitleWidget instances; overlaying staged modal edits onto draft_widget ensures Inspector top previews respond live across all target types without mutating self.config
