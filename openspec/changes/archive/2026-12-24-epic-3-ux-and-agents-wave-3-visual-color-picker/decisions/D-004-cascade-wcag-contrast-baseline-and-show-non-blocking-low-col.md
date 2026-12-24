---
id: D-004
title: Cascade WCAG contrast baseline and show non-blocking low-color downsampling readout
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-3-ux-and-agents-wave-3-visual-color-picker
created_at: 2026-12-24T08:24:18Z
---

## Choice
Resolve WCAG contrast reference background as widget.bg -> globals.bg -> active theme palette.bg -> #1e1e2e baseline (labeled vs theme / vs ~dark, and vs #cdd6f4 light baseline when editing bg); default Basic16/None terminals to Swatches while keeping 256/Truecolor browsable with a subtle downsample_color footer notice

## Why
Provides accurate contrast guidance even on transparent backgrounds and lets users author portable truecolor configs from low-color terminals while clearly previewing downsampled output
