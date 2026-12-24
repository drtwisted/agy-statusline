# Tasks

## 1. Wave 2 Phase Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 3 Phase handoff changes (`epic-4-rounded-pills-ux-wave-2-phase-1-spec-config-and-rustdoc` and `epic-4-rounded-pills-ux-wave-2-phase-2-agents-docs-and-sync-test`) via `openspec new change` and verify both appear with `proposal` done and `isPlanningComplete: false` in `openspec list`.

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Execute `epic-4-rounded-pills-ux-wave-2-phase-1-spec-config-and-rustdoc` via `apply-wave` (consolidate authoritative Option A TUI UX guideline requirements and historical-spec precedence clause into `tui-rounded-design-system`, populate `openspec/config.yaml` with TUI-scoped `context` and conditional `"When touching src/tui/..."` per-artifact `rules`, and align module-level rustdoc in `src/tui/style.rs` and `src/tui/icons.rs`) and verify `openspec validate --specs --strict --report findings`, `cargo test --lib tui::style`, `cargo test --lib tui::icons`, and `cargo clippy --all-targets -- -D warnings` pass.
- [ ] 2.2 Execute `epic-4-rounded-pills-ux-wave-2-phase-2-agents-docs-and-sync-test` via `apply-wave` (author concise repo-root `AGENTS.md` checklist + helper lookup table, author comprehensive `docs/tui-ux-guidelines.md` visual/UX reference, and add a lightweight doc-to-code helper sync unit test in `src/tui/style.rs`) and verify `cargo test --lib tui::style`, `cargo test`, and `cargo clippy --all-targets -- -D warnings` pass.

## Workflow follow-up

- Execute Phases `2.1` and `2.2` sequentially via `apply-wave`.
- Once both phases are archived and checked off, validate `epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines` strictly, sync Wave 2 specs cleanly, archive `epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines`, and run `decisions.py sync --change epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines`.
