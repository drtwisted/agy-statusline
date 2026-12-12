---
id: D-003
title: Sanitize raw span text directly in render_title before control-char stripping
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-6-phase-3-title-renderer-and-golden-verification
created_at: 2026-12-12T12:37:05Z
tags: render, title, sanitization
---

## Choice
Concatenate span.text from RenderedSegment::spans into a buffer and pass directly to sanitize_title_text instead of calling RenderedSegment::plain_text() first.

## Why
RenderedSegment::plain_text() filters out all ASCII control characters before strip_ansi can parse ESC sequences, which would leave orphaned CSI parameters (e.g. [31m) and drop \n/\t instead of converting them to spaces.

## Alternatives
Calling seg.plain_text() before sanitize_title_text (rejected because custom widgets emitting raw ANSI or newlines would produce garbled output).

## Impact
Guarantees custom v2 widgets emitting ANSI/OSC escapes or newlines/tabs normalize cleanly to single-line plain text in src/render/title.rs.
