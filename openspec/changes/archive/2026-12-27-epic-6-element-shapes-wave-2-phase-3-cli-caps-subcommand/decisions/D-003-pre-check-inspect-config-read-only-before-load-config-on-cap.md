---
id: D-003
title: Pre-check inspect_config_read_only before load_config on caps mutations
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-6-element-shapes-wave-2-phase-3-cli-caps-subcommand
created_at: 2026-12-27T13:12:09Z
---

## Choice
Check inspect_config_read_only first and refuse degraded configs with exit 1 before delegating healthy/v0 configs to load_config and atomic save_config

## Why
Guarantees corrupt target files are never touched while preserving standard v0 pre-migration backups and _local metadata
