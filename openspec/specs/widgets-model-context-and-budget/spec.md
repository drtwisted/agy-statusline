# widgets-model-context-and-budget Specification

## Purpose

Defines the 6 built-in LLM telemetry, context occupancy, and usage/budget widgets (`model`, `context_window`, `context_bar`, `tokens`, `quota`, and `cost`) registered in `WidgetRegistry::with_builtins()`, sharing unified `E6` number formatting and threshold severity hints.

## Requirements

### Requirement: Model identity and effort widget (A3)
The widget catalog SHALL provide the `model` widget displaying the active model's human-readable display name or canonical ID, optional reasoning effort tier (suppressing duplicate trailing parenthesized effort tags already embedded in the chosen name), optional `"icon"` glyph, `raw`/`minimalist` output, and `NoData`/`Empty` hiding when model metadata is absent.

#### Scenario: Rendering model with display name, ID mode, and effort tier
- **WHEN** `model` renders with `show_effort = true`, `name_source = "display_name"` vs. `"id"`, and `raw` mode toggled
- **THEN** it renders the chosen model label with optional parenthesized effort spans (`SpanRole::Paren` for `dim_parens`) and emits zero escape sequences

#### Scenario: Suppressing duplicate trailing effort suffix on embedded model names
- **WHEN** `model` renders a payload with `display_name: "Gemini 4 Hydrogen (Low)"` and `effort: "low"` (or `"Gemini Carbon (Medium)"` with `effort: "medium"`) under `show_effort = true` with `short_effort = false` or `short_effort = true`
- **THEN** it emits the model name once without appending a redundant `"(low)"`, `"(L)"`, `"(medium)"`, or `"(M)"` suffix, while still appending effort when the name does not end with a matching effort tag

### Requirement: Context window occupancy and progress bar widgets (A4, A5)
The widget catalog SHALL provide `context_window` and `context_bar` widgets computing used or remaining percentage and optional token ratios from `RenderContext.payload.context_window`, honoring `E6` `NumberFormatConfig`, `exceeds_200k_tokens` escalation, configurable bar widths/styles, and warn/critical severity thresholds.

#### Scenario: Rendering context_window and context_bar across thresholds and styles
- **WHEN** `context_window` and `context_bar` render against nominal (`36.8%`) and high-context (`>85%` or `exceeds_200k_tokens: true`) payloads across `ascii`, `blocks`, and `braille` bar styles and configurable `width`
- **THEN** `context_window` formats percentages and token ratios using `effective_number_format`, `context_bar` renders an accurate proportional bar clamped to `[0.0, 100.0]`, and both emit `Warning`/`Critical` severity hints above their configured thresholds

### Requirement: Token count breakdown widget (A6)
The widget catalog SHALL provide the `tokens` widget supporting `split`, `total`, `input`, `output`, and `cached` display modes across either cumulative session totals or latest-turn `current_usage`, formatted via `E6` `NumberFormatConfig` with `Zero` and `NoData` hide signals.

#### Scenario: Rendering tokens across modes and zero/missing usage
- **WHEN** `tokens` renders with `mode` set to `split`, `total`, `input`, `output`, or `cached` (and `scope` set to `cumulative` or `current_turn`)
- **THEN** each mode formats the exact token totals via `format_u64` and sets `is_zero = true` when displayed tokens equal `0` or `no_data = true` when `context_window` is absent

### Requirement: Dynamic multi-bucket quota widget (A7)
The widget catalog SHALL provide `quota` resolving `payload.quota` across orthogonal `window` modes (`5h` default with `18_000s` guard, `weekly`, `any`) and `selection` modes (`active_model` with exact-ID and Gemini/Neon/Carbon/Helium/Hydrogen vs. 3P family matching, `lowest_remaining`, `specific`, `all`), with human labels and severity hints.

#### Scenario: Selecting quota buckets across active_model, lowest_remaining, specific, and all modes
- **WHEN** `quota` renders a multi-bucket payload such as `quota_buckets_and_cost.json` under `active_model`, `lowest_remaining`, `specific`, and `all` selection modes
- **THEN** legacy windowless `<= 18_000s` payloads retain all buckets under default `window: "5h"`, `active_model` matches `payload.model.id` (falling back to lowest remaining non-disabled bucket when absent), `lowest_remaining` chooses the minimum remaining bucket with deterministic key tie-breaking, `specific` matches the configured `bucket` key regardless of `window`, and `all` renders a sorted summary bounded by `max_buckets`

#### Scenario: Selecting quota buckets across window, family, and human-label modes
- **WHEN** `quota` renders a live Antigravity family+window payload (`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly` or underscored/delimited variants) across `window` (`5h`, `weekly`, `any`), `selection` (`active_model`, `all`), and `show_bucket_name` (`auto`, `human`, `raw`, legacy `always`, `never`)
- **THEN** `active_model` maps Gemini/Neon/Carbon/Helium/Hydrogen models to `gemini` buckets and other models to `3p` buckets within the requested window, `default_label` emits single-mention `"5h"`/`"7d"`/`"quota"`/`""` labels, and default rendering never leaks raw JSON bucket keys

### Requirement: Session cost widget (A8)
The widget catalog SHALL provide the `cost` widget formatting `total_usd` (with optional `subagent_usd` breakdown and `~` estimated marker) via shared `E6` currency formatting and reporting `is_zero` when cost is `$0` and `no_data` when cost metadata is absent.

#### Scenario: Formatting session cost with subagent breakdown and zero hiding
- **WHEN** `cost` renders a zero-cost payload with `hide_when: ["zero"]` versus a non-zero estimated payload with `show_subagent = true`
- **THEN** zero cost hides cleanly when `HideCondition::Zero` is configured, while non-zero estimated cost renders formatted USD with optional `~` prefix and parenthesized subagent cost

### Requirement: Built-in registry wiring for all 6 model, context, and budget widgets
`WidgetRegistry::with_builtins()` SHALL register `model`, `context_window`, `context_bar`, `tokens`, `quota`, and `cost` under `WidgetCategory::ModelContext` and `WidgetCategory::UsageBudget` with complete `OptionDescriptor` metadata, searchable keywords, and panic-free escape-free rendering across all mock scenarios, fixtures, and empty contexts.

#### Scenario: Querying and rendering all 6 Phase 3 widgets via default registry
- **WHEN** `WidgetRegistry::with_builtins()` renders all 6 Phase 3 widgets against all 5 `MockScenario` states, all Wave 1 payload fixtures (including `quota_buckets_and_cost.json`), and `RenderContext::default()`
- **THEN** every widget resolves cleanly, emits zero raw ANSI/OSC 8 escape bytes, and never panics
