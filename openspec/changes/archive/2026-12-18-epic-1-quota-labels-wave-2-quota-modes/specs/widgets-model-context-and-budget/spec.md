# Spec Delta

## MODIFIED Requirements

### Requirement: Dynamic multi-bucket quota widget (A7)
The widget catalog SHALL provide the `quota` widget resolving `payload.quota` deterministically across orthogonal `window` modes (`5h` default, `weekly`, `any`) and four `selection` modes (`active_model` with exact-ID and Gemini/3P family matching, `lowest_remaining`, `specific`, `all`), with remaining percentage/amount, optional reset countdowns, single-mention human default labels, `show_bucket_name` modes (`auto`, `human`, `raw`/`always`, `never`), and severity hints.

#### Scenario: Selecting quota buckets across active_model, lowest_remaining, specific, and all modes
- **WHEN** `quota` renders a multi-bucket payload such as `quota_buckets_and_cost.json` under `active_model`, `lowest_remaining`, `specific`, and `all` selection modes
- **THEN** legacy windowless payloads retain all buckets under default `window: "5h"`, `active_model` matches `payload.model.id` (falling back to lowest remaining non-disabled bucket when absent), `lowest_remaining` chooses the minimum remaining bucket with deterministic key tie-breaking, `specific` matches the configured `bucket` key regardless of `window` (case-insensitive fallback, `no_data` if missing), and `all` renders a sorted summary bounded by `max_buckets`

#### Scenario: Selecting quota buckets across window, family, and human-label modes
- **WHEN** `quota` renders a live Antigravity family+window payload (`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`) across `window` (`5h`, `weekly`, `any`), `selection` (`active_model`, `all`), and `show_bucket_name` (`auto`, `human`, `raw`, legacy `always`, `never`)
- **THEN** `active_model` maps Gemini models to `gemini-*` and other models to `3p-*` within the requested window, `default_label` emits single-mention `"5h"`/`"7d"`/`"quota"`/`""` labels, and default rendering never leaks raw JSON bucket keys
