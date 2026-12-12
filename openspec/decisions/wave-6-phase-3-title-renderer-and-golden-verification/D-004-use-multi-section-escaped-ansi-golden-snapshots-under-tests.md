---
id: D-004
title: Use multi-section escaped-ANSI golden snapshots under tests/snapshots/render_engine
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-6-phase-3-title-renderer-and-golden-verification
created_at: 2026-12-12T12:37:05Z
tags: testing, snapshots, render-engine
---

## Choice
Store [plain], [ansi] (with ESC rendered as <ESC>), and [title] sections together in each tests/snapshots/render_engine/*.snap file.

## Why
Keeps status-line plain, ANSI/OSC 8, and --title outputs synchronized per case in human-readable, git-diff-friendly files without emitting raw terminal escapes.

## Alternatives
Writing separate .plain, .ansi, and .title files per case or storing raw ESC bytes (rejected as noisier to review and unsafe in terminals).

## Impact
11 deterministic .snap files under tests/snapshots/render_engine/ verified via tests/render_engine_integration.rs.
