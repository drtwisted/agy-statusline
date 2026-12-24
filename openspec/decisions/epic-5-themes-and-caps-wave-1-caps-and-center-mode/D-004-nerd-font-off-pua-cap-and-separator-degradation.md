---
id: D-004
title: Nerd Font Off PUA cap and separator degradation
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-5-themes-and-caps-wave-1-caps-and-center-mode
created_at: 2026-12-24T19:54:01Z
---

## Choice
Solid PUA caps on bg-styled widgets degrade to 1-cell padded bg spaces (matching Option A pill width); transparent or unknown PUA caps strip to empty; thin PUA separators map to deterministic ASCII/UTF-8 (|, /, ·)

## Why
Preserves zero-PUA terminal safety and pill width stability when Nerd Font is Off.
