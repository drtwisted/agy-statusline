# Tasks

## 1. Wave 1 Phase Handoff Scaffolding

- [x] 1.1 Scaffold all three proposal-only Tier 3 phase handoff changes (`epic-2-workbench-themes-wave-1-phase-1-quota-isolation-and-model-dedup`, `epic-2-workbench-themes-wave-1-phase-2-google-model-mocks-and-snapshots`, and `epic-2-workbench-themes-wave-1-phase-3-stale-hook-diagnostics-and-inspector-ux`) via `openspec new change` and verify all three appear with `proposal` done and `isPlanningComplete: false` in `openspec list --json` and `openspec status --change <phase> --json`.

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Complete `epic-2-workbench-themes-wave-1-phase-1-quota-isolation-and-model-dedup` (broadened `QuotaWidget` window/family/metadata classification, Gemini Neon/Carbon/Helium/Hydrogen family recognition, `18_000s` `5h` guard, and `ModelWidget` duplicate trailing effort suppression) and verify `cargo test --lib widgets::catalog::budget widgets::catalog::model && cargo test --test widgets_model_budget` passes.
- [x] 2.2 Complete `epic-2-workbench-themes-wave-1-phase-2-google-model-mocks-and-snapshots` (migrate all 5 `MockScenario` builders to Google Gemini Helium/Neon/Carbon with `1_048_576` context windows, tune `gemini-5h` severity headroom, update mock-driven unit tests and `tests/snapshots/render_engine/preset_*` while keeping the 11 legacy replay fixtures and `3p-*` quota unit tests intact) and verify `cargo test` passes with zero regressions.
- [ ] 2.3 Complete `epic-2-workbench-themes-wave-1-phase-3-stale-hook-diagnostics-and-inspector-ux` (read-only canonical path & metadata `hook.command_stale` diagnostic in `src/host/doctor.rs`, one-action hook refresh to `current_exe` in `[Host: agy]`, Inspector `[+ Duplicate]` at `widget_index + 1`, and explicit `Draft:` vs. `Placed:` headers) and verify `cargo test --lib host::doctor tui::host_tab tui::inspector && cargo test --test host_integration --test tui_gallery_inspector_and_interaction --test tui_welcome_themes_host_dialogs --test tui_e2e_workbench` passes.

## Workflow follow-up

- Execute Phases `1` through `3` sequentially via `apply-wave`.
- Once all three phases are archived and tasks `2.1` through `2.3` are checked, validate `epic-2-workbench-themes-wave-1-quota-and-models` strictly, sync its delta specs into `openspec/specs/`, sync its decisions via `decisions.py sync --change epic-2-workbench-themes-wave-1-quota-and-models`, and archive `epic-2-workbench-themes-wave-1-quota-and-models`.
