# Spec Delta

## MODIFIED Requirements

### Requirement: Model identity and effort widget (A3)
The widget catalog SHALL provide the `model` widget displaying the active model's human-readable display name or canonical ID, optional reasoning effort tier (suppressing duplicate trailing parenthesized effort tags already embedded in the chosen name), optional `"icon"` glyph, `raw`/`minimalist` output, and `NoData`/`Empty` hiding when model metadata is absent.

#### Scenario: Rendering model with display name, ID mode, and effort tier
- **WHEN** `model` renders with `show_effort = true`, `name_source = "display_name"` vs. `"id"`, and `raw` mode toggled
- **THEN** it renders the chosen model label with optional parenthesized effort spans (`SpanRole::Paren` for `dim_parens`) and emits zero escape sequences

#### Scenario: Suppressing duplicate trailing effort suffix on embedded model names
- **WHEN** `model` renders a payload with `display_name: "Gemini 4 Hydrogen (Low)"` and `effort: "low"` (or `"Gemini Carbon (Medium)"` with `effort: "medium"`) under `show_effort = true` with `short_effort = false` or `short_effort = true`
- **THEN** it emits the model name once without appending a redundant `"(low)"`, `"(L)"`, `"(medium)"`, or `"(M)"` suffix, while still appending effort when the name does not end with a matching effort tag

### Requirement: Dynamic multi-bucket quota widget (A7)
The widget catalog SHALL provide `quota` resolving `payload.quota` across orthogonal `window` modes (`5h` default with `18_000s` guard, `weekly`, `any`) and `selection` modes (`active_model` with exact-ID and Gemini/Neon/Carbon/Helium/Hydrogen vs. 3P family matching, `lowest_remaining`, `specific`, `all`), with human labels and severity hints.

#### Scenario: Selecting quota buckets across active_model, lowest_remaining, specific, and all modes
- **WHEN** `quota` renders a multi-bucket payload such as `quota_buckets_and_cost.json` under `active_model`, `lowest_remaining`, `specific`, and `all` selection modes
- **THEN** legacy windowless `<= 18_000s` payloads retain all buckets under default `window: "5h"`, `active_model` matches `payload.model.id` (falling back to lowest remaining non-disabled bucket when absent), `lowest_remaining` chooses the minimum remaining bucket with deterministic key tie-breaking, `specific` matches the configured `bucket` key regardless of `window`, and `all` renders a sorted summary bounded by `max_buckets`

#### Scenario: Selecting quota buckets across window, family, and human-label modes
- **WHEN** `quota` renders a live Antigravity family+window payload (`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly` or underscored/delimited variants) across `window` (`5h`, `weekly`, `any`), `selection` (`active_model`, `all`), and `show_bucket_name` (`auto`, `human`, `raw`, legacy `always`, `never`)
- **THEN** `active_model` maps Gemini/Neon/Carbon/Helium/Hydrogen models to `gemini` buckets and other models to `3p` buckets within the requested window, `default_label` emits single-mention `"5h"`/`"7d"`/`"quota"`/`""` labels, and default rendering never leaks raw JSON bucket keys
