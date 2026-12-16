---
id: D-002
title: 33-widget default label table and content-label edge cases
mode: attended
actor: joint
stage: explore
status: active
scope: change:epic-1-quota-labels-wave-1-widget-labels
created_at: 2026-12-16T19:27:12Z
tags: catalog, labels, wave-1
---

## Choice
Assign non-empty defaults to context_window ("ctx"), memory ("RAM"), subagents ("sub"), git_worktree ("wt"), and tokens (mode-aware: "tok"/"in"/"out"/"cached", and "" for split while keeping inner in:/out: tokens unless raw); keep empty default ("") on all other 22 data widgets (including cli_version where custom label overrides opt-in show_product, and interim quota before Wave 2); keep tool_confirmation and link options.label as primary content text with supports_label: false alongside structural layout elements (custom_text, custom_symbol, separator, flex_spacer).

## Why
Preserves readable out-of-the-box defaults for ambiguous metrics without leaking raw payload keys, lets users rename or clear any data widget label uniformly, and avoids conflating decorative prefixes with primary content text in link and tool_confirmation.

## Alternatives
Making tool_confirmation and link use WidgetInstance.label for primary content (would break raw mode semantics where primary content must stay visible); removing tokens split inner in:/out: tokens (would degrade readability).

## Impact
Phase 2 migrates all 33 catalog widgets with exhaustive label behavior tests.
