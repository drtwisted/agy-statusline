---
id: D-003
title: Expand show_bucket_name enum to auto, human, raw, and never with legacy always alias
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-1-quota-labels-wave-2-quota-modes
created_at: 2026-12-18T20:57:12Z
tags: quota, options, backward-compat
---

## Choice
Expand quota options.show_bucket_name to four enum values (auto default, human, raw, never) while accepting legacy 'always' as a backward-compatible alias for 'raw'; auto suppresses per-bucket tags in single-bucket modes (even on fallback) and emits humanized tags in selection=all

## Why
Gives users explicit control between smart defaults, forced human tags, opt-in raw payload keys for debugging/legacy configs, and fully hidden tags without breaking schemaVersion 1 configs using show_bucket_name=always

## Alternatives
Keep only 3 enum values auto/always/never (rejected because users cannot explicitly request humanized bucket tags on single-bucket or fixed-window views)
