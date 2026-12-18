---
id: D-003
title: Align Wave 1 catalog default_label audit expectation for quota
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-1-quota-labels-wave-2-phase-1-quota-window-family-and-labels
created_at: 2026-12-18T21:07:57Z
---

## Choice
Updated tests/widgets_git_layout_and_catalog.rs to expect default_label "5h" for widget_ids::QUOTA.

## Why
audit_all_33_builtin_widgets_label_classification_defaults_and_precedence asserts exact default_label values across all 33 widgets and failed on quota returning "5h" instead of pre-Wave-2 "".

## Alternatives
Leave tests/widgets_git_layout_and_catalog.rs untouched (leaves full cargo test red at the Phase 1 boundary).

## Impact
Keeps full cargo test green in Phase 1 without touching any Phase 2 files.
