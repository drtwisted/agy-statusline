---
id: D-003
title: Read-only cache guard on IngestOptions for preview
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-7-phase-3-preview-doctor-and-e2e-verification
created_at: 2026-12-12T15:48:57Z
---

## Choice
Added pub read_only_cache: bool (default false) to IngestOptions so preview reads warm cache entries without creating directories or writing cache files on disk.

## Why
Guarantees preview --payload and --stdin remain strictly read-only on disk even when payloads reference real Git repositories, without breaking any existing IngestOptions callers.
