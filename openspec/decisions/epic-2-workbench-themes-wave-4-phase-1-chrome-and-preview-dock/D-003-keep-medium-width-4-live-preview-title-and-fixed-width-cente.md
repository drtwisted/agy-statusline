---
id: D-003
title: Keep medium-width [4] Live Preview title and fixed-width centered mock pill
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:epic-2-workbench-themes-wave-4-phase-1-chrome-and-preview-dock
created_at: 2026-12-21T13:24:42Z
---

## Choice
Use 18-col '─[4] Live Preview ' + 14-col '<{:^12}>' when bottom_header avail is 32..45 (60..79 cols), and pad mock_badge_rect to 12 cols centered with top_strip fallback whenever bottom_header lacks badge space.

## Why
Preserves '[4] Live Preview' visibility at 60x20 (expected by Settings responsive tests) while guaranteeing non-overlapping hit rects that match rendered glyphs for every MockScenario down to 40x12.
