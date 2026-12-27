---
id: D-001
title: Confirm miniz_oxide dependency declaration
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-5-themes-and-caps-wave-3-phase-1-theme-share-codec-and-cli
created_at: 2026-12-25T20:34:02Z
---

## Choice
Add miniz_oxide = { version = "0.8", default-features = false, features = ["with-alloc"] } to Cargo.toml

## Why
User approved the minimal pure-Rust deflate/inflate feature set preserving opt-level=s and unsafe_code=deny.
