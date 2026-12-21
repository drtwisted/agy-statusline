# Tasks

## 1. Mock Scenario Migration

- [x] 1.1 Update all five `MockScenario` builders and unit tests in `src/widgets/mocks.rs` to Google Gemini Helium (`Idle`), Gemini Neon (`Working`, `HighContext`), and Gemini Carbon (`ToolConfirm`, `Error`) with `context_window_size: Some(1_048_576)`, proportionally scaled token counts preserving percentages and `exceeds_200k_tokens`, and severity-tuned `gemini-5h`/`gemini-weekly` headroom (`HighContext`: 24%/42%, `Error`: 5%/12%) across all 4 Antigravity quota buckets.

## 2. Test and Golden Snapshot Updates

- [x] 2.1 Update mock-driven unit and integration tests (`src/widgets/catalog/model.rs`, `src/widgets/catalog/budget.rs`, `tests/widget_contract_and_mocks.rs`, `tests/widgets_model_budget.rs`, `tests/render_engine_integration.rs`, and any CLI/TUI tests asserting on `MockScenario` outputs) while preserving all 11 legacy replay fixtures in `tests/fixtures/payloads/` and dedicated `3p-*` third-party quota family tests untouched.
- [x] 2.2 Refresh mock-driven preset golden snapshots under `tests/snapshots/render_engine/preset_*` (verifying zero changes to `tests/fixtures/payloads/*`, `tests/snapshots/replay_smoke/*`, and `tests/snapshots/render_engine/fixture_*`).
- [x] 2.3 Verify `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, full `cargo test`, `openspec validate epic-2-workbench-themes-wave-1-phase-2-google-model-mocks-and-snapshots --strict`, and `decisions.py validate --change epic-2-workbench-themes-wave-1-phase-2-google-model-mocks-and-snapshots --strict` all pass with zero regressions.
