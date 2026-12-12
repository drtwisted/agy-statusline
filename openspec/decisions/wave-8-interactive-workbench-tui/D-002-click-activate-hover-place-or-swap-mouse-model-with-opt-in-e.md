---
id: D-002
title: Click-activate/hover-place-or-swap mouse model with opt-in experimental drag-and-drop
mode: attended
actor: human
stage: explore
status: active
scope: change:wave-8-interactive-workbench-tui
created_at: 2026-12-12T18:04:53Z
tags: tui, mouse, interaction
---

## Choice
Primary mouse reorder/placement uses click-to-activate an element, hover over empty slot/other widget to preview place/swap indicator, click to execute, and click active element again or press Esc to deselect; experimental drag-and-drop is opt-in (off by default) with explicit caveat that it may be flaky in some terminals/tmux/SSH; full keyboard parity and hovered-pane scroll routing

## Why
Reliable across all SGR terminals, tmux, and SSH sessions while remaining tactile and supporting both bar reordering and gallery placement

## Alternatives
Always-on mouse drag-and-drop only (flaky in tmux/SSH); click plus move buttons only
