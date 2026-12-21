---
id: D-003
title: Pin AGY_STATUSLINE_NERD_FONT=0 in isolated binary-spawning test harnesses
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-2-workbench-themes-wave-2-phase-3-nerd-font-detection-and-widget-icons
created_at: 2026-12-21T11:00:32Z
---

## Choice
Set AGY_STATUSLINE_NERD_FONT=0 in all isolated CARGO_BIN_EXE test helpers (E2eSandbox, harness::run_piped_isolated, tui_e2e_workbench::run_binary_piped_isolated, cli_host_and_transfer::TempSandbox)

## Why
Subprocess binaries invoke CliEnv::from_process() which scans system-wide font dirs; pinning AGY_STATUSLINE_NERD_FONT=0 guarantees deterministic golden snapshots across hosts with or without Nerd Fonts while dedicated Nerd Font E2E tests override it explicitly
