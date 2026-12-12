---
id: D-003
title: Git diff-stat paren spans, worktree label, and Phase 3 registry bound
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-5-phase-4-git-and-layout-composition-widgets
created_at: 2026-12-12T09:31:07Z
tags: phase-4, widgets, git
---

## Choice
Wrap paired diff stats in SpanRole::Paren spans, prefix non-raw git_worktree with "wt ", and relax tests/widgets_model_budget.rs registry.len() from == 23 to >= 23

## Why
Matches Phase 3 dim_parens convention, respects supports_raw on git_worktree, and follows design.md guidance to preserve Phase 3 assertions once all 33 builtins are registered

## Alternatives
Unparenthesized diff stats; updating Phase 3 test to == 33

## Impact
src/widgets/catalog/git.rs and tests/widgets_model_budget.rs
