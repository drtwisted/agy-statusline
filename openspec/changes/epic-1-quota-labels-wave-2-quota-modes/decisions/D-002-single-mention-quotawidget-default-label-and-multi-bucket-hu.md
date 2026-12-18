---
id: D-002
title: Single-mention QuotaWidget default_label and multi-bucket human tags
mode: attended
actor: joint
stage: explore
status: active
scope: change:epic-1-quota-labels-wave-2-quota-modes
created_at: 2026-12-18T20:57:12Z
tags: quota, labels, multi-bucket
---

## Choice
Return default_label '5h' for window=5h and '7d' for window=weekly across active_model, lowest_remaining, and all modes (mentioning the window once as the outer prefix label while per-bucket auto tags in selection=all print family-only '3P'/'Gemini'); return '' for selection=all with window=any (pairing with full per-bucket '3P 5h'/'Gemini 7d' tags), 'quota' for single-bucket window=any, and bucket-suffix-derived '5h'/'7d'/'quota' for selection=specific

## Why
Avoids repeating '5h' on every bucket in selection=all while keeping fixed-window multi-bucket output self-explanatory standalone and clearable to '' via Wave 1 WidgetInstance.label

## Alternatives
Omit outer label in selection=all and repeat <Family> <Window> per bucket (more verbose); omit window everywhere in selection=all+5h (ambiguous standalone)
