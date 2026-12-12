---
id: D-004
title: Cross-platform cache and home isolation in run_piped_isolated
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-7-phase-1-cli-routing-piped-render-and-safeguards
created_at: 2026-12-12T14:30:43Z
---

## Choice
Isolate AGY_STATUSLINE_CONFIG, HOME/USERPROFILE=/Users/dev, XDG_CACHE_HOME, COLORTERM, TERM, and PATH='' while clearing NO_COLOR, COLUMNS, XDG_CONFIG_HOME, AGY_STATUSLINE_CACHE_DIR, APPDATA, and LOCALAPPDATA.

## Why
Prevents host developer configs, caches, git repository state, and Windows/Unix home directories from leaking into deterministic replay_smoke golden snapshots.
