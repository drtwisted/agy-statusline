# Design

## Context

See `proposal.md` for motivation and `openspec/changes/epic-2-workbench-themes-wave-1-quota-and-models/design.md` (Decision 2) for the parent wave contract.

`src/widgets/mocks.rs` currently uses Anthropic Claude (`Claude Opus 4.1`, `Claude Sonnet 4.5` at `200_000` context window) for `Working`, `HighContext`, and `Error`, and `Gemini 2.5 Pro` (`1_000_000` context window) for `Idle` and `ToolConfirm`. With Phase 1's `QuotaWidget` recognizing `"gemini"`, `"neon"`, `"carbon"`, `"helium"`, and `"hydrogen"` as `"gemini"` family models, all five `MockScenario` states can now showcase Google's current Gemini model lineup with `1_048_576` (1 MiB / 1M-token) context windows and tuned `gemini-5h` / `gemini-weekly` severity headroom.

## Goals / Non-Goals

**Goals:**
- Migrate all five `MockScenario` builders in `src/widgets/mocks.rs` to Google Gemini Helium, Neon, and Carbon with `context_window_size: Some(1_048_576)` and proportionally scaled token counts preserving existing percentages and `exceeds_200k_tokens` warning/critical triggers.
- Tune `gemini-5h` and `gemini-weekly` quota values in `HighContext` (`24%` Warning, `42%` weekly) and `Error` (`5%` Critical, `12%` weekly) so mock-driven `quota` previews exercise Normal, Warning, and Critical severities cleanly.
- Update mock-driven unit/integration tests and mock-driven preset golden snapshots (`tests/snapshots/render_engine/preset_*`).

**Non-Goals:**
- Modifying any of the 11 legacy replay fixtures in `tests/fixtures/payloads/` or `antigravity_live_quota.json` or any `tests/snapshots/replay_smoke/*` snapshots.
- Modifying fixture-driven `tests/snapshots/render_engine/fixture_*` snapshots.
- Removing or weakening dedicated `3p-*` third-party quota family routing unit/integration tests in `src/widgets/catalog/budget.rs` and `tests/widgets_model_budget.rs`.
- Modifying `Config::default()`, `src/host/`, or `src/tui/` (Phase 3 / Waves 2–4).

## Decisions

### Decision 1: Exact Five-Scenario Google Gemini Model, Token, and Quota Table
- **Choice:** Update the five builders in `src/widgets/mocks.rs` as follows (all with `context_window_size: Some(1_048_576)`):
  1. `Idle`: `id: "gemini-helium"`, `display_name: "Gemini Helium"`, `effort: "low"`, `total_input_tokens: Some(19_400)`, `total_output_tokens: Some(3_600)` (`used_percentage: Some(2.2)`, `remaining_percentage: Some(97.8)`, `exceeds_200k_tokens: Some(false)`), `gemini-5h: 92% (16_200s)`, `gemini-weekly: 88% (432_000s)`.
  2. `Working`: `id: "gemini-neon"`, `display_name: "Gemini Neon"`, `effort: "high"`, `total_input_tokens: Some(336_600)`, `total_output_tokens: Some(51_400)` (`used_percentage: Some(37.0)`, `remaining_percentage: Some(63.0)`, `exceeds_200k_tokens: Some(false)` — keeping `current_usage` at `46_000` in / `3_400` out / `24_000` cached for realistic single-turn counts), `gemini-5h: 84% (11_700s)`, `gemini-weekly: 79% (345_600s)`.
  3. `ToolConfirm`: `id: "gemini-carbon"`, `display_name: "Gemini Carbon"`, `effort: "medium"`, `total_input_tokens: Some(44_800)`, `total_output_tokens: Some(5_500)` (`used_percentage: Some(4.8)`, `remaining_percentage: Some(95.2)`, `exceeds_200k_tokens: Some(false)`), `gemini-5h: 74% (9_900s)`, `gemini-weekly: 69% (302_400s)`.
  4. `HighContext`: `id: "gemini-neon"`, `display_name: "Gemini Neon"`, `effort: "xhigh"`, `total_input_tokens: Some(816_800)`, `total_output_tokens: Some(110_200)` (`used_percentage: Some(88.4)`, `remaining_percentage: Some(11.6)`, `exceeds_200k_tokens: Some(true)`), `gemini-5h: 24% (4_800s)` (Warning), `gemini-weekly: 42% (172_800s)`, `3p-5h: 71% (10_800s)`, `3p-weekly: 65% (259_200s)`.
  5. `Error`: `id: "gemini-carbon"`, `display_name: "Gemini Carbon"`, `effort: "high"`, `total_input_tokens: Some(945_200)`, `total_output_tokens: Some(84_500)` (`used_percentage: Some(98.2)`, `remaining_percentage: Some(1.8)`, `exceeds_200k_tokens: Some(true)`), `gemini-5h: 5% (1_080s)` (Critical), `gemini-weekly: 12% (86_400s)`, `3p-5h: 35% (3_600s)`, `3p-weekly: 50% (172_800s)`.
- **Rationale:** Keeps every scenario's token sum proportional to its percentage of `1_048_576`, gives `Working` clean compact figures (`in:336.6k out:51.4k`), and preserves Warning (`24%`) and Critical (`5%`) `quota` severity states on `gemini-5h` under active-model selection.

### Decision 2: Scoped Snapshot & Test Updates
- **Choice:** Update only mock-asserting tests and mock-driven `tests/snapshots/render_engine/preset_*` snapshots (`preset_default_working_100.snap`, `preset_detailed_working_100.snap`, `preset_high-contrast_working_100.snap`, `preset_nerd-font_working_100.snap`, and any other `preset_*` snapshots referencing `MockScenario::Working`). Leave all files under `tests/fixtures/payloads/`, `tests/snapshots/replay_smoke/`, and `tests/snapshots/render_engine/fixture_*` untouched.
- **Rationale:** Prevents unintended churn to legacy replay regression suites and keeps `3p-*` quota coverage intact via explicit unit/integration tests.

## Risks / Trade-offs

- **[Other test targets (such as TUI or CLI preview tests) asserting `"Claude Opus 4.1"`, `"in:64.2k out:9.8k"`, or `"5h 68%"` from `MockScenario::Working`]** → Run full `cargo test` during implementation and update any mock-driven assertions cleanly while verifying zero legacy fixture changes.
