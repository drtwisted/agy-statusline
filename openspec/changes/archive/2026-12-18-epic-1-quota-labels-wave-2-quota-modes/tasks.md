# Tasks

## 1. Wave 2 Phase Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 3 Phase handoff changes (`epic-1-quota-labels-wave-2-phase-1-quota-window-family-and-labels` and `epic-1-quota-labels-wave-2-phase-2-mocks-fixtures-presets-and-e2e`) via `openspec new change` and verify both appear with `proposal` done and `isPlanningComplete: false` in `openspec list --json` and `openspec status --change <phase> --json`.

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Plan, implement, verify, and archive `epic-1-quota-labels-wave-2-phase-1-quota-window-family-and-labels` (orthogonal `window` option `5h`/`weekly`/`any`, case-insensitive `-5h`/`-weekly`/`-7d` suffix filtering with legacy windowless fallback and missing-window hiding, `active_model` exact-ID -> `gemini`/`3p` family -> lowest-remaining resolution, single-mention `QuotaWidget::default_label`, 4-mode `show_bucket_name` `auto`/`human`/`raw`/`never` with legacy `"always"` alias, updated `QUOTA_OPTIONS` descriptions, and unit/integration tests); verify with `cargo test --lib widgets::catalog::budget` and `cargo test --test widgets_model_budget --test render_engine_integration`.
- [x] 2.2 Plan, implement, verify, and archive `epic-1-quota-labels-wave-2-phase-2-mocks-fixtures-presets-and-e2e` (Depends on: `2.1` — real-shape 4-bucket `MockScenario` updates in `src/widgets/mocks.rs`, 12th canonical replay fixture `tests/fixtures/payloads/antigravity_live_quota.json` with `tests/harness/mod.rs` and `tests/replay_smoke.rs` coverage preserving all 11 legacy fixtures, `detailed` preset golden snapshot alignment, TUI Property Inspector dimmed option description/notice footer in `src/tui/inspector.rs`, and TUI/CLI E2E verification); verify with `cargo test --lib widgets::mocks tui::inspector` and `cargo test --test widget_contract_and_mocks --test replay_smoke --test render_engine_integration --test tui_gallery_inspector_and_interaction --test tui_e2e_workbench --test cli_e2e` plus full `cargo test`.

## Workflow follow-up

- Execute `epic-1-quota-labels-wave-2-phase-1-quota-window-family-and-labels` and `epic-1-quota-labels-wave-2-phase-2-mocks-fixtures-presets-and-e2e` sequentially via `apply-wave`.
- Once both phases are archived and `2.1`–`2.2` are checked, validate `epic-1-quota-labels-wave-2-quota-modes` strictly, sync specs (`quota-window-and-family-modes`, `widgets-model-context-and-budget`, `widget-contract-and-mocks`, `tui-gallery-inspector-and-interaction`), run `decisions.py sync --change epic-1-quota-labels-wave-2-quota-modes`, and archive `epic-1-quota-labels-wave-2-quota-modes`.
