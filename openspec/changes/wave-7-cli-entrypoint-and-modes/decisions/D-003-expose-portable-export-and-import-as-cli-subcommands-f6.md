---
id: D-003
title: Expose portable export and import as CLI subcommands (F6)
mode: attended
actor: joint
stage: explore
status: active
scope: change:wave-7-cli-entrypoint-and-modes
created_at: 2026-12-12T13:40:45Z
tags: cli, config, export, import
---

## Choice
Expose export [--output <path>] and import <path|-> [--merge] [--allow-custom-commands] [--overwrite-corrupt] as first-class CLI subcommands backed by Wave 2 src/config/transfer.rs.

## Why
Reuses already-implemented Wave 2 portable export, RFC 7396 Merge Patch, v2 custom_command safety inspection, and corrupt-config backup safeguards for scriptable dotfiles workflows with zero new dependencies.

## Alternatives
Keeping export and import TUI-only in Wave 8.
