---
id: D-003
title: TUI hook command formatting fallback to BareName
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-8-phase-4-welcome-themes-host-and-dialogs
created_at: 2026-12-12T19:27:55Z
---

## Choice
Try CommandStrategy::Auto first and fall back to CommandStrategy::BareName only on CommandFormatError::MissingCurrentExecutable

## Why
Preserves Auto resolution in normal CLI/TUI runs while keeping Welcome and Host hook toggles functional in headless tests or environments without current_exe or PATH.
