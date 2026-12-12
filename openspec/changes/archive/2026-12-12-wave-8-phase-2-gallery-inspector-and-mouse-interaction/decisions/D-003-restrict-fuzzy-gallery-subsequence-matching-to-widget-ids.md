---
id: D-003
title: Restrict fuzzy gallery subsequence matching to widget IDs
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-8-phase-2-gallery-inspector-and-mouse-interaction
created_at: 2026-12-12T18:39:12Z
---

## Choice
Match substring across id/display_name/description/keywords and ordered subsequence matching strictly on desc.id

## Why
Prevents false positives such as 'git' matching 'Working Directory' (g..i..t) while still matching fuzzy ID queries like 'ctxw' -> 'context_window'
