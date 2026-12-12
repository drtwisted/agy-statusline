---
id: D-003
title: Owned vs borrowed piped deadline worker entrypoints
mode: unattended
actor: agent
stage: implementation
status: active
scope: change:wave-7-phase-1-cli-routing-piped-render-and-safeguards
created_at: 2026-12-12T14:30:43Z
---

## Choice
Expose both run_piped_owned (for io::stdin() and SlowReader deadline tests) and run_piped_borrowed (for &mut R in run_with_io/run_with_env), sharing render_piped_bytes and emit_with_timeout.

## Why
Rust std::thread::spawn requires 'static ownership to return immediately on recv_timeout without joining a wedged OS stdin pipe, while borrowed &mut R preserves ergonomic unit-test ergonomics for run_with_io/run_with_env.
