---
id: D-001
title: Availability-aware Nerd Font tab and PUA filtering in Symbol Picker
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-5-themes-and-caps-wave-2-pickers-and-preview-ux
created_at: 2026-12-24T20:20:49Z
---

## Choice
Hide the Nerd Font tab (and PUA Powerline caps inside the Caps tab) when Nerd Font is unavailable/Off; show Caps, Emoji, and Symbols tabs when Off and include Nerd Font tab plus PUA Powerline caps when active

## Why
Guarantees zero BMP PUA leakage under Nerd Font Off while matching user expectations to show Nerd Font symbols only when available.
