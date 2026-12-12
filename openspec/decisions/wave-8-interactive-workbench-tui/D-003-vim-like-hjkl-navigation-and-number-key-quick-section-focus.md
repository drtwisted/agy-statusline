---
id: D-003
title: Vim-like hjkl navigation and number-key quick section focus
mode: attended
actor: human
stage: explore
status: active
scope: change:wave-8-interactive-workbench-tui
created_at: 2026-12-12T18:04:54Z
tags: tui, keyboard, vim
---

## Choice
Support vim-like h/j/k/l navigation (plus g/G top/bottom) across panes and 2D gallery grid alongside arrow keys, plus number keys 1-4 for immediate quick-focus of workbench sections ([1] Top Strip/Tabs, [2] Primary Gallery/Tab Pane, [3] Property Inspector/Details, [4] Bottom Status Bar Preview) whenever not typing in a text input

## Why
Provides fast keyboard-first ergonomics matching modern terminal tools while avoiding keybinding collisions with text input fields

## Alternatives
Tab-only section cycling and arrow-only navigation
