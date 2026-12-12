---
id: D-004
title: Abstract TerminalGuard over TerminalLifecycle for panic-safe testable teardown
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-8-phase-1-tui-shell-state-and-layout
created_at: 2026-12-12T18:19:51Z
---

## Choice
Parameterize TerminalGuard<L: TerminalLifecycle> over an enter/teardown trait with an AtomicBool idempotency flag and Mutex-wrapped prior panic hook restoration on non-unwinding Drop.

## Why
Allows unit tests to verify teardown ordering and panic-hook unwinding behavior deterministically without touching a real OS TTY or duplicating teardown logic.
