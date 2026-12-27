---
id: D-002
title: Active-config export defaults and strict theme ID validation
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-5-themes-and-caps-wave-3-phase-1-theme-share-codec-and-cli
created_at: 2026-12-25T20:34:02Z
---

## Choice
Default active-config export to id="custom-theme" and name="Custom Theme" when omitted; validate theme IDs strictly against ^[a-zA-Z0-9][a-zA-Z0-9._-]{0,63}$ rejecting '..' and path separators

## Why
Keeps quick CLI theme export ergonomic while guaranteeing filename-safe, traversal-proof preset IDs.
