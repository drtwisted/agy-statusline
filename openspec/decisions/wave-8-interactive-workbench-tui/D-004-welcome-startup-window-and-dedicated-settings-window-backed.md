---
id: D-004
title: Welcome startup window and dedicated Settings window backed by _local.workbench
mode: attended
actor: human
stage: explore
status: active
scope: change:wave-8-interactive-workbench-tui
created_at: 2026-12-12T18:04:54Z
tags: tui, welcome, settings, config
---

## Choice
Show a Welcome window on startup with welcome message, upfront setup options (starter preset quick-pick, experimental drag-and-drop toggle with flakiness note, optional agy hook setup), and a 'Don't show again' checkbox unchecked by default (no redundant repeat Welcome trigger in main chrome); introduce a dedicated Settings window housing Workbench Preferences (_local.workbench: welcome_dismissed, drag_and_drop, hover_feedback) and Global Styling (E9 config.globals)

## Why
Gives new users clear onboarding and centralizes local workbench preferences and global styling cleanly; storing local preferences under Config.extra['_local'] ensures export_portable strips them automatically without breaking schemaVersion 1

## Alternatives
Repeating a Welcome reopen button in chrome and folding workbench prefs into ad-hoc Inspector toggles
