---
id: D-004
title: Decompose Wave 4 into three atomic sequential phases
mode: unattended
actor: agent
stage: planning
status: active
scope: change:epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux
created_at: 2026-12-21T13:15:21Z
---

## Choice
Split epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux into phase-1-chrome-and-preview-dock (1-row [1] nav header, clean [2]/[3] titles, consolidated [4] Live Preview with Mock cycle pill and adaptive Title row), phase-2-nerd-font-tui-and-settings (centralized TuiIcons BMP PUA glyphs across TUI chrome plus Nerd Font and Theme BG controls in Settings and Welcome), and phase-3-themes-browser-and-e2e (3-kind Themes filter tabs, 5-dot swatches, live Theme BG toggle, Welcome starter Layout/Color controls, and full responsive E2E verification)

## Why
Separates layout geometry refactoring from icon/settings wiring and Themes browser/E2E verification so each phase has clean file boundaries and independently passing tests
