---
id: D-001
title: Theme share codec stack and size limits
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-5-themes-and-caps-wave-3-theme-sharing-and-pills
created_at: 2026-12-25T08:06:56Z
---

## Choice
Direct miniz_oxide + in-tree RFC 4648 base64url with 64 KiB max encoded and 256 KiB max decompressed limits

## Why
Zero C dependencies, preserves unsafe_code=deny and lean opt-level=s binary profile, and stops decompression bombs before JSON parsing via decompress_to_vec_with_limit.
