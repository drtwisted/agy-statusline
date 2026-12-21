# Proposal

## Why

The built-in `MockScenario` contexts powering the interactive TUI Workbench, CLI `preview`, and preset golden snapshots still showcase Anthropic Claude (`Claude Opus 4.1`, `Claude Sonnet 4.5` at `200_000` context) and legacy `Gemini 2.5 Pro` instead of Google's **Gemini Neon**, **Gemini Carbon**, and **Gemini Helium** (`1_048_576` context window). Migrating the mock baseline now ensures Waves 2–4 author theme palettes, Nerd Font previews, and TUI snapshots against accurate Google model examples without double-churning golden files.

## What Changes

- Update `src/widgets/mocks.rs`:
  - Migrate all five `MockScenario` builders to `context_window_size: Some(1_048_576)` with proportionally scaled token counts preserving existing percentages and `exceeds_200k_tokens` warning/critical triggers:
    - `Idle`: `gemini-helium` / `"Gemini Helium"` (`effort: "low"`)
    - `Working`: `gemini-neon` / `"Gemini Neon"` (`effort: "high"`)
    - `ToolConfirm`: `gemini-carbon` / `"Gemini Carbon"` (`effort: "medium"`)
    - `HighContext`: `gemini-neon` / `"Gemini Neon"` (`effort: "xhigh"`, `88.4%` used, `gemini-5h: 24%` Warning)
    - `Error`: `gemini-carbon` / `"Gemini Carbon"` (`effort: "high"`, `98.2%` used, `gemini-5h: 5%` Critical)
- Update mock-driven unit tests and golden snapshots (`src/widgets/mocks.rs`, `src/widgets/catalog/model.rs`, `tests/widget_contract_and_mocks.rs`, `tests/widgets_model_budget.rs`, `tests/render_engine_integration.rs`, and `tests/snapshots/render_engine/preset_*`).
- Preserve all 11 legacy replay fixtures in `tests/fixtures/payloads/` (and their `tests/snapshots/replay_smoke/` snapshots) plus dedicated `3p-*` third-party quota family unit tests untouched.

## Capabilities

### New Capabilities
- None.

### Modified Capabilities
- `widget-contract-and-mocks`: Update the five canonical `MockScenario` contexts to Google Gemini Helium, Neon, and Carbon with `1_048_576` context windows and severity-appropriate Gemini quota headroom.
- `quota-window-and-family-modes`: Align mock preview expectations with the all-Gemini mock lineup while keeping legacy replay fixtures and `3p-*` unit test coverage intact.

## Impact

- **Parent Wave:** `openspec/changes/epic-2-workbench-themes-wave-1-quota-and-models/`
- **Depends on:** `epic-2-workbench-themes-wave-1-phase-1-quota-isolation-and-model-dedup` (Gemini Neon/Carbon/Helium family matching in `QuotaWidget`).
- **Consumed by:** `epic-2-workbench-themes-wave-1-phase-3-stale-hook-diagnostics-and-inspector-ux` and Waves 2–4 (`epic-2-workbench-themes-wave-2-*` through `wave-4-*`).
