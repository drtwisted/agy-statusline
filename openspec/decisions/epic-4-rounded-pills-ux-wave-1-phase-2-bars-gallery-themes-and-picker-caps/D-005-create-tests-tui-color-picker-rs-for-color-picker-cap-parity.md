---
id: D-005
title: Create tests/tui_color_picker.rs for Color Picker cap parity suite
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-4-rounded-pills-ux-wave-1-phase-2-bars-gallery-themes-and-picker-caps
created_at: 2026-12-24T10:44:01Z
---

## Choice
Create tests/tui_color_picker.rs covering active tab pill and all Cyan/DarkGray swatch caps across 160x45..40x12 under NerdFontMode::On/Off

## Why
tests/tui_color_picker.rs was absent in the repo yet explicitly referenced by task 2.1 verification command cargo test --test tui_shell_and_layout --test tui_color_picker.
