---
id: D-003
title: Match exact CLI --command-strategy absolute flag and WorkbenchApp field names
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-2-workbench-themes-wave-1-phase-3-stale-hook-diagnostics-and-inspector-ux
created_at: 2026-12-21T09:58:08Z
tags: implementation, doctor, tui
---

## Choice
Used '--command-strategy absolute' in hook.command_stale remediation text, CommandFormatOptions { strategy, config_path } in host_tab.rs, and WorkbenchApp's selected_bar_widget/selected_title_widget/interaction.clear_active() in interaction.rs.

## Why
Aligns diagnostics remediation and TUI helpers with the actual CLI parser (CliCommandStrategy::Absolute -> 'absolute') and existing WorkbenchApp/CommandFormatOptions types.

## Alternatives
Hardcoding hypothetical --command-strategy absolute-path or non-existent field names from design pseudocode.

## Impact
Users copy-pasting the doctor remediation get a valid CLI command, and duplicate/refresh helpers integrate seamlessly with existing selection and undo state.
