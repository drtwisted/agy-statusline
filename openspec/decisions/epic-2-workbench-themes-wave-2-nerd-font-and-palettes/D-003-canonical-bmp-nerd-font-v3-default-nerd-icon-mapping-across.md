---
id: D-003
title: Canonical BMP Nerd Font v3 default_nerd_icon mapping across all 33 widgets and suppression rules
mode: attended
actor: joint
stage: explore
status: active
scope: change:epic-2-workbench-themes-wave-2-nerd-font-and-palettes
created_at: 2026-12-21T10:20:58Z
---

## Choice
Assign Nerd Fonts v3 BMP PUA codepoints (U+E000..=U+F8FF) across 28 icon-bearing widgets (27 data/alert widgets minus context_bar plus link; context_bar, custom_text, custom_symbol, separator, flex_spacer return None), honor options.icon omitted -> default_nerd_icon when active & !raw, options.icon='' -> explicit suppression, options.icon='<glyph>' -> verbatim override, suppress auto Nerd Font icons in render_title (--title), suppress AgentStateWidget ASCII indicator when default Nerd Font icon emits, and enrich ICON_OPTION presets with BMP Nerd Font glyphs.

## Why
BMP PUA codepoints guarantee 1-cell width in width.rs and broad Nerd Fonts v2.3+/v3.x compatibility; explicit empty-string suppression mirrors Epic 1 label semantics; disabling auto icons in --title avoids PUA tofu boxes in OS window title bars.
