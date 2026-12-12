# Proposal

## Why

Model identity, context window utilization, progress bars, token breakdowns, multi-bucket quota tracking, and session cost all operate on LLM telemetry and share `E6` numeric formatting, percentage/threshold severity hints, and budget semantics. Implementing them together ensures consistent formatting and threshold behavior across every telemetry widget.

## What Changes

- **Model & Context Occupancy Widgets (`src/widgets/catalog/model.rs`):**
  - Implement `model` (`A3`: display name vs. model ID, optional effort tier display, `"icon"` glyph option, `raw`/`minimalist` handling).
  - Implement `context_window` (`A4`: used/remaining percentage, used/capacity token ratio via `E6` number formatting, `exceeds_200k_tokens` warning hint, threshold severity hints).
  - Implement `context_bar` (`A5`: configurable bar width, ASCII/Unicode/block styles, optional inline percentage label, warn/critical thresholds, zero raw ANSI).
- **Token Economics, Dynamic Quota & Cost Widgets (`src/widgets/catalog/budget.rs`):**
  - Implement `tokens` (`A6`: `mode: split | total | input | output | cached`, latest-turn vs. cumulative toggle, `E6` number formatting, `Zero`/`NoData` hiding).
  - Implement `quota` (`A7`: dynamic multi-bucket selection `active_model | lowest_remaining | specific | all` with `bucket` key, `max_buckets` cap, `show_reset` timer formatting, `unit: percent | amount`, `show_bucket_name: auto | always | never`, deterministic tie-breaking, disabled/exhausted highlighting).
  - Implement `cost` (`A8`: total USD, optional subagent cost breakdown, optional `~` estimated indicator, `E6` precision/decimals, `Zero`/`NoData` hiding).
- **Registry Wiring & Tests (`src/widgets/catalog/mod.rs`, `src/widgets/registry.rs`, `tests/widgets_model_budget.rs`):**
  - Register all 6 telemetry/budget widgets in `WidgetRegistry::with_builtins()` with complete `OptionDescriptor` metadata and `E7` hide signals.
  - Add thorough unit and integration tests covering `quota_buckets_and_cost.json`, all 5 `MockScenario` states, every quota selection mode, bar width edge cases, `E6` `precise`/`compact`/`whole` modes, and missing/zero telemetry.
- **Out of Scope:** Agent/session/env widgets (Phase 2) and Git/layout widgets (Phase 4).

## Capabilities

### New Capabilities
- `widgets-model-context-and-budget`: Built-in LLM telemetry and resource widgets (`model`, `context_window`, `context_bar`, `tokens`, dynamic multi-bucket `quota`, and `cost`) with unified `E6` formatting and severity hints.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-5-widget-system/`.
- Depends on: `wave-5-phase-1-widget-contract-registry-and-mocks`.
- Consumed by: `wave-5-phase-4-git-and-layout-composition-widgets` (full catalog verification), Wave 6 (`src/render/`), and Wave 8 (`src/tui/`).
