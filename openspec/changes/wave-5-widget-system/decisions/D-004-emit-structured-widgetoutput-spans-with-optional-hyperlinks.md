---
id: D-004
title: Emit structured WidgetOutput spans with optional hyperlinks instead of raw ANSI/OSC 8
mode: attended
actor: human
stage: explore
status: active
scope: change:wave-5-widget-system
created_at: 2026-12-12T08:29:45Z
tags: explore, output-contract, osc8
---

## Choice
Widgets return structured WidgetOutput containing OutputSpan items (text, semantic role, optional style override, optional sanitized hyperlink); Wave 6 emits OSC 8 in statusLine mode and drops hyperlink/style metadata in --title mode

## Why
Guarantees 100% clean plain-text --title degradation, accurate Wave 6 grapheme width measurement, and zero escape-sequence parsing across C1/C3/D3 hyperlinks

## Alternatives
Option B: emit raw OSC 8 escape sequences inside Wave 5 widgets and strip them in Wave 6

## Impact
git_status (opt-in hyperlink adding git_remote demand), git_remote (default-on hyperlink), and link emit sanitized span URLs
