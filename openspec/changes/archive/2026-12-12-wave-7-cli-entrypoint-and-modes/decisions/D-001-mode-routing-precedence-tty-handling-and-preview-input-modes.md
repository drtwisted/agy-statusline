---
id: D-001
title: Mode routing precedence, TTY handling, and preview input modes
mode: attended
actor: joint
stage: explore
status: active
scope: change:wave-7-cli-entrypoint-and-modes
created_at: 2026-12-12T13:40:44Z
tags: cli, routing, tty, preview
---

## Choice
Explicit subcommands always take precedence over stdin TTY detection; without a subcommand, --title runs piped title mode, non-TTY stdin runs piped statusLine mode, and TTY stdin requires TTY stdout to launch Interactive TUI (non-TTY stdout exits 2 with a clear error). preview supports mutually exclusive --scenario (default working), --payload <file>, or --stdin plus --width, --title, --preset, and --plain.

## Why
Prevents CI/script invocations with redirected stdin from accidentally entering piped render mode, prevents TUI escape codes from corrupting redirected stdout, and keeps preview predictable across terminals and scripts.

## Alternatives
Implicit stdin auto-detection inside preview or top-level --tui/--render override flags.
