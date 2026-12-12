---
id: D-003
title: Return structured RenderedStatusLine IR with StyledRuns and WidgetHitSpans for Wave 8 TUI
mode: attended
actor: human
stage: explore
status: active
scope: change:wave-6-layout-and-rendering-engine
created_at: 2026-12-12T11:20:21Z
tags: explore, tui, hit-testing, ir
---

## Choice
Expose RenderedStatusLine containing per-line ansi string, plain string, display_width, ordered StyledRun items (text, resolved fg/bg/bold/dim/hyperlink, widget_index, half-open [start_col, end_col)), and WidgetHitSpan metadata (line_index, widget_index, widget_id, widget_type, [start_col, end_col) covering widget and padding, truncated, merged_with_prev) plus hit_test(line_index, col)

## Why
Gives Wave 8 Ratatui bottom-bar rendering 1:1 visual fidelity with zero ANSI re-parsing and exact mouse click-to-widget hit testing

## Alternatives
Option B: return ANSI strings plus raw (widget_index, start_col, end_col) tuples only

## Impact
Wave 7 prints ansi directly to stdout while Wave 8 consumes styled_runs and hit_test directly
