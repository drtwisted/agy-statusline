---
id: D-003
title: Pre-flight all-target validation and partial statusLine option preservation in host_cmd
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-7-phase-2-host-and-config-subcommands
created_at: 2026-12-12T15:37:55Z
---

## Choice
Inspect existing hooks via inspect_hooks and format all target commands prior to mutating settings.json; preserve untouched statusLine fields when partial flags like --padding are supplied

## Why
Prevents --all from leaving settings.json half-mutated when one target fails formatting, conflicts without --force, or lacks a sidecar snapshot, and avoids resetting stack_with_default or enabled when updating only --padding
