---
id: D-004
title: Box ImportExportDialog inside ActiveDialog
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-8-phase-4-welcome-themes-host-and-dialogs
created_at: 2026-12-12T19:27:56Z
---

## Choice
Store ActiveDialog::ImportExport(Box<ImportExportDialog>) instead of an inline struct variant

## Why
Satisfies clippy::large_enum_variant (-D warnings) by keeping ActiveDialog compact alongside smaller modal variants.
