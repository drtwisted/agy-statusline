---
id: D-004
title: TUI Inspector Common Styling label controls and universal OptionText empty-string persistence
mode: attended
actor: joint
stage: explore
status: active
scope: change:epic-1-quota-labels-wave-1-widget-labels
created_at: 2026-12-16T19:27:13Z
tags: tui, inspector, ux, wave-1
---

## Choice
Add CommonLabel and CommonLabelReset ([Reset label]) rows to Inspector Common Styling for widgets with supports_label == true, matching the existing [Clear fg]/[Clear bg] pattern. Committing an empty buffer stores Some("") when default != "" (or None when default == ""), committing text equal to default normalizes to None, and [Reset label] sets instance.label = None and clears legacy options["label"]. Apply the same val == default rule to generic OptionText in commit_text_capture.

## Why
Provides keyboard- and mouse-discoverable distinction between explicitly hiding a default label (Some("")) and resetting to the widget default (None), and fixes clearing non-empty OptionText defaults such as cli_version.prefix.

## Alternatives
Keyboard-only reset hotkey without a clickable row (inconsistent with mouse-first Inspector and [Clear fg]/[Clear bg]); special-casing only CommonLabel without fixing OptionText (leaves cli_version.prefix un-clearable).

## Impact
Phase 3 implements Inspector rows, state badges, commit_text_capture fix, and TUI tests.
