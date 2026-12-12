---
id: D-005
title: Preserve MergeTargetHidden across separators, prune/collapse FlexSpacers, and keep flex collapsed during Stage 3
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-6-phase-2-multiline-layout-budget-and-spans
created_at: 2026-12-12T12:00:45Z
supersedes: D-004
---

## Choice
Preserve merge_target_hidden propagation across explicit separator widgets (carried forward from superseded D-004), prune trailing FlexSpacers and collapse consecutive FlexSpacers in normalize_tokens while suppressing unbounded leading flex spaces in materialize_line (preserving bounded right-alignment), and pass FlexMode::Collapsed whenever Stage 3 truncation runs so remaining FlexSpacers stay at 0 cells.

## Why
Explicit separators must not mask a preceding hidden merge target; Stage 2 drops or initial hides can leave trailing, consecutive, or unbounded leading FlexSpacers; and Stage 3 wide-grapheme truncation can leave content_and_sep_width slightly below max_width where spare-width redistribution would otherwise re-insert spurious leading flex spaces.

## Alternatives
Keep D-004 without trailing/consecutive/unbounded-leading flex cleanup, or pass bounded Option<usize> into materialize_line after Stage 3 truncation.

## Impact
src/render/layout.rs and tests/render_multiline_layout.rs
