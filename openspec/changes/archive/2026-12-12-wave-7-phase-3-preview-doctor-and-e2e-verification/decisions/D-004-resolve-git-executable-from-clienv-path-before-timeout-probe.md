---
id: D-004
title: Resolve git executable from CliEnv PATH before timeout probe
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-7-phase-3-preview-doctor-and-e2e-verification
created_at: 2026-12-12T15:48:57Z
---

## Choice
doctor resolves the git binary path from CliEnv's PATH snapshot via find_git_executable before invoking run_command_with_timeout with a 400ms budget.

## Why
Prevents parent-process PATH leakage during deterministic unit tests and matches Wave 4 CommandEnv PATH resolution semantics across Unix and Windows.
