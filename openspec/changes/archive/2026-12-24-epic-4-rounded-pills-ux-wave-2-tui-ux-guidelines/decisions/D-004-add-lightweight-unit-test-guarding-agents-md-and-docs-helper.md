---
id: D-004
title: Add lightweight unit test guarding AGENTS.md and docs helper name sync with style.rs
mode: attended
actor: human
stage: explore
status: active
scope: change:epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines
created_at: 2026-12-24T16:15:12Z
---

## Choice
Add a lightweight unit test in src/tui/style.rs verifying every documented helper name in AGENTS.md and docs/tui-ux-guidelines.md matches shipped public style.rs / icons.rs APIs

## Why
Prevents silent doc-to-code drift across future TUI refactors using zero external tooling.
