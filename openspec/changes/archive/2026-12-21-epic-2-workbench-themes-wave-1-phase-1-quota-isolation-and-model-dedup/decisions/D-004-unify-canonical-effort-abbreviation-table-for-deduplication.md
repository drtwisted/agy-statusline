---
id: D-004
title: Unify canonical effort abbreviation table for deduplication and formatting
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-2-workbench-themes-wave-1-phase-1-quota-isolation-and-model-dedup
created_at: 2026-12-21T09:36:32Z
---

## Choice
Share canonical_effort_abbr across has_trailing_effort_suffix and abbreviate_effort, recognizing single-letter forms (l/m/h) alongside full and alias tokens (low, medium/med, high, max/xhigh, minimal/min, none/off).

## Why
Ensures embedded abbreviated tags like (M) match effort medium under both short_effort=false and short_effort=true without duplicating the effort mapping.

## Alternatives
Maintain separate match tables for abbreviate_effort and suffix deduplication.

## Impact
src/widgets/catalog/model.rs
