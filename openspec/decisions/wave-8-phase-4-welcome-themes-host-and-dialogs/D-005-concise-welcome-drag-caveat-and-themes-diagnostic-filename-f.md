---
id: D-005
title: Concise Welcome drag caveat and Themes diagnostic filename formatting
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-8-phase-4-welcome-themes-host-and-dialogs
created_at: 2026-12-12T19:27:56Z
---

## Choice
Keep WelcomeRow::DragCaveat concise (matching Settings) and display the diagnostic file basename in [2] Themes while rendering full path in [3] Theme Details

## Why
Prevents long temp/home paths and caveat text from truncating or wrapping mid-filename inside 60-80 column viewports.
