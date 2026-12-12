---
id: D-005
title: Share degraded badge injection and read-only config inspector
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-7-phase-3-preview-doctor-and-e2e-verification
created_at: 2026-12-12T15:48:58Z
---

## Choice
Exposed inspect_config_read_only in src/cli/mod.rs and pub(crate) fn inject_degraded_badge in src/cli/piped.rs so preview and doctor share identical non-mutating config inspection and degraded badge logic.

## Why
Eliminates duplicated symlink/migration/badge logic while keeping Wave 2's auto-migrating load_config untouched.
