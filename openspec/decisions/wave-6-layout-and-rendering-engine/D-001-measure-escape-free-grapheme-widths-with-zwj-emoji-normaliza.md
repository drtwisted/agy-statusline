---
id: D-001
title: Measure escape-free grapheme widths with ZWJ/emoji normalization and ST-terminated OSC 8
mode: attended
actor: human
stage: explore
status: active
scope: change:wave-6-layout-and-rendering-engine
created_at: 2026-12-12T11:20:21Z
tags: explore, width, unicode, osc8
---

## Choice
Create a shared render::width module using unicode-segmentation and unicode-width 0.2 over escape-free OutputSpan text, normalizing compound emoji/ZWJ/VS16 grapheme clusters to 2 cells, treating PUA Nerd Font glyphs as 1 cell, stripping/zeroing control bytes, and emitting ST-terminated OSC 8 hyperlinks (0 width by construction)

## Why
Measuring escape-free spans eliminates ANSI/OSC parsing drift, keeps right-aligned flex spacers and TUI hit spans accurate across Nerd Font and compound emoji, and requires zero new crate dependencies

## Alternatives
Option B: naive UnicodeWidthStr::width without per-grapheme ZWJ/emoji normalization

## Impact
Shared width and ANSI-stripping utilities in src/render/width.rs align production layout with tests/harness/mod.rs
