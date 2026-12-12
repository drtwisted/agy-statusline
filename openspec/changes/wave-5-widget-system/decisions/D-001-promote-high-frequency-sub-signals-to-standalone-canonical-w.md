---
id: D-001
title: Promote high-frequency sub-signals to standalone canonical widgets (33 total)
mode: attended
actor: human
stage: explore
status: active
scope: change:wave-5-widget-system
created_at: 2026-12-12T08:29:44Z
tags: explore, catalog, widget-ids
---

## Choice
Keep all 22 existing widget_ids::ALL intact and add 11 standalone canonical IDs (subagents, tasks, cycle_mode, sandbox, vim_mode, conversation_title, account, cli_version, git_branch, git_changes, custom_symbol) for 33 total v1 widgets

## Why
Enables 1-click TUI gallery placement and independent positioning of high-frequency signals (such as vim_mode, conversation_title, git_branch, git_changes, custom_symbol) without breaking existing Wave 2 presets or schemas

## Alternatives
Option A: keep strictly 22 composite widget IDs and select all sub-signals via widget options

## Impact
Phase 1 additively extends widget_ids::ALL in src/config/schema.rs and git_branch/git_changes demand mapping in src/ingest/demand.rs
