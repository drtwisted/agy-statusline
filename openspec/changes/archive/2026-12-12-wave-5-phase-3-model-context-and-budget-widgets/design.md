# Design

## Context

See `proposal.md`, parent wave `openspec/changes/wave-5-widget-system/design.md`, and archived Phases 1–2 (`src/widgets/{contract,options,hide,format,registry,mocks}.rs` and `src/widgets/catalog/mod.rs`). Phase 3 implements the 6 LLM telemetry, context, and budget widgets grouped into `src/widgets/catalog/model.rs` and `src/widgets/catalog/budget.rs`.

## Goals / Non-Goals

**Goals:**
- Implement `model`, `context_window`, `context_bar`, `tokens`, `quota`, and `cost` with consistent `E6` `effective_number_format` usage, semantic `Severity` thresholds, `SpanRole::Paren` for parenthesized details (`dim_parens`), and `E7` hide signals.
- Implement deterministic, well-tested multi-bucket quota selection (`active_model`, `lowest_remaining`, `specific`, `all`) handling arbitrary future bucket keys, disabled buckets, missing fractions, and reset timers.
- Register all 6 widgets in `src/widgets/catalog/mod.rs::register_builtins()`.

**Non-Goals:**
- Implementing Phase 4 Git or layout/composition widgets.
- Emitting raw ANSI color escapes (severity and optional color hints remain structured on `RenderedSegment`/`OutputSpan`).

## Decisions

### 1. `src/widgets/catalog/model.rs` (`WidgetCategory::ModelContext`)
- **`model` (`widget_ids::MODEL`):**
  - Options: `icon` (`ICON_OPTION`), `name_source` (`Enum`: `display_name | id`, default `display_name`, falls back to the other if blank), `show_effort` (`Bool`, default `true`), `short_effort` (`Bool`, default `false` e.g., `high` -> `H`, `medium` -> `M`, `low` -> `L`).
  - Uses `SpanRole::Paren` for `(` and `)` around effort tier so Wave 6 `dim_parens` works cleanly.
  - `HideSignals`: `no_data`/`is_empty` when neither `display_name` nor `id` is non-blank; returns `Hidden` when unavailable.
- **`context_window` (`widget_ids::CONTEXT_WINDOW`):**
  - Resolves used percentage from `ctx_win.used_percentage`, else `100.0 - remaining_percentage`, else derived from `(total_input_tokens + total_output_tokens) / context_window_size * 100.0` (clamped `0.0..=100.0`, guarding NaN/zero denominator).
  - Options: `icon` (`ICON_OPTION`), `display` (`Enum`: `percent | remaining | tokens | both`, default `percent`), `warn_percent` (`Int`, default `70`, `1..=100`), `critical_percent` (`Int`, default `85`, `1..=100`), `label` (`Text`, default `"ctx"`).
  - Severity: `Critical` if used >= `critical_percent`, `Warning` if used >= `warn_percent` OR `payload.exceeds_200k_tokens == Some(true)`, else `Normal`.
  - Respects `effective_number_format(instance, globals)` and `effective_raw(instance, globals)`.
- **`context_bar` (`widget_ids::CONTEXT_BAR`):**
  - Shares the exact same occupancy percentage & threshold severity helper as `context_window`.
  - Options: `width` (`Int`, default `10`, `4..=40`), `style` (`Enum`: `ascii | blocks | braille`, default `ascii` — `[====      ]`, `████░░░░░░`, `⣿⣿⣀⣀⣀`), `show_percent` (`Bool`, default `true`), `warn_percent` (`Int`, default `70`, `1..=100`), `critical_percent` (`Int`, default `85`, `1..=100`), `icon` (`ICON_OPTION`).
  - Returns `Hidden` if context occupancy cannot be computed (`no_data = true`).

### 2. `src/widgets/catalog/budget.rs` (`WidgetCategory::UsageBudget`)
- **`tokens` (`widget_ids::TOKENS`):**
  - Options: `mode` (`Enum`: `split | total | input | output | cached`, default `split`), `scope` (`Enum`: `cumulative | current_turn`, default `cumulative`), `show_cached` (`Bool`, default `false` — appends cached count in `split` mode when > 0), `icon` (`ICON_OPTION`).
  - Cumulative reads `total_input_tokens`, `total_output_tokens`, and `current_usage.cache_read_input_tokens`; `current_turn` reads `current_usage.{input_tokens, output_tokens, cache_read_input_tokens}`.
  - Uses `format_u64` with `effective_number_format`; sets `is_zero = true` when all displayed counts equal `0`, `no_data = true` when backing fields are absent.
- **`quota` (`widget_ids::QUOTA`):**
  - Options:
    - `selection` (`Enum`: `active_model | lowest_remaining | specific | all`, default `active_model`)
    - `bucket` (`Text`, default `""` — used when `selection == "specific"`)
    - `max_buckets` (`Int`, default `3`, `1..=8` — used when `selection == "all"`)
    - `unit` (`Enum`: `percent | amount`, default `percent`)
    - `show_reset` (`Bool`, default `true` — formats `reset_in_seconds` via `format_duration_secs`)
    - `show_bucket_name` (`Enum`: `auto | always | never`, default `auto` — `auto` shows compact bucket label in `all` mode or when `active_model` fell back to another bucket)
    - `warn_percent` (`Int`, default `30`, `1..=100`), `critical_percent` (`Int`, default `10`, `1..=100`)
    - `icon` (`ICON_OPTION`)
  - Deterministic bucket resolution:
    - Each bucket's remaining ratio is `remaining_fraction.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 1.0))`.
    - `lowest_remaining`: compares non-disabled buckets first (unless all buckets are disabled); orders by `(remaining_fraction ascending, remaining_amount ascending, key lexicographical)` so tie-breaking is 100% deterministic.
    - `active_model`: exact match on `payload.model.id` (then case-insensitive match), falling back to `lowest_remaining` when absent.
    - `specific`: exact match on `bucket` (then case-insensitive match); returns `Hidden` with `no_data = true` when missing or `bucket` is blank.
    - `all`: iterates `BTreeMap` keys in sorted order up to `max_buckets`, joining compactly with `" | "` (ASCII-safe) or `" / "`, setting overall severity to the worst bucket's severity.
  - Disabled/exhausted (`disabled == Some(true)` or remaining == `0.0`) elevates severity to `Critical`.
- **`cost` (`widget_ids::COST`):**
  - Options: `icon` (`ICON_OPTION`), `show_subagent` (`Bool`, default `false`), `show_estimated_tilde` (`Bool`, default `true`).
  - Formats `total_usd` (and optional `subagent_usd` in `SpanRole::Paren`) via `format_currency_usd(amount, effective_number_format(instance, globals))`.
  - Sets `is_zero = total_usd.abs() < 1e-9` (or formatted `$0` / `$0.00`), `no_data = payload.cost.is_none() || total_usd.is_none()`.

### 3. Registration & Test Strategy
- Wire `model::register(registry)` and `budget::register(registry)` inside `src/widgets/catalog/mod.rs::register_builtins()`.
- Keep existing Phase 2 integration tests green (if `tests/widgets_agent_session_env.rs` asserted exact total registry size `17`, check and ensure it asserts `>= 17` or checks the 17 Phase 2 IDs cleanly without breaking across Phases 3–4!).
- Add comprehensive `tests/widgets_model_budget.rs` testing `quota_buckets_and_cost.json`, all 5 `MockScenario` states, all 11 Wave 1 fixtures, `E6` modes, all 4 quota selection modes, `context_bar` styles/widths, `E7` hide conditions, `raw`/`minimalist`, and empty contexts.

## Risks / Trade-offs

- **Existing Phase 2 test checking exact registry count** -> Check `tests/widgets_agent_session_env.rs` during task 1.3 and ensure Phase 2 tests verify presence of all 17 Phase 2 IDs cleanly alongside the expanded 23-widget registry.
- **Float edge cases in quota (`remaining_fraction` > 1.0, < 0.0, NaN) and context percentages** -> Clamp finite fractions/percentages defensively and handle missing/NaN values cleanly without panicking.
