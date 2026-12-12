---
id: D-004
title: Non-subcommand piped panic guard isolation and subcommand arg scanning
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-7-phase-2-host-and-config-subcommands
created_at: 2026-12-12T15:37:56Z
---

## Choice
Skip leading --config <val>, --config=<val>, and --title tokens in args_have_known_subcommand and wrap only non-subcommand piped invocations in run_guarded with the silent panic hook

## Why
Ensures global --config flags before subcommands (including --config install) are classified accurately so subcommand parse errors exit 2 under non-TTY stdin while piped invocations preserve exit-0 circuit-breaker safety
