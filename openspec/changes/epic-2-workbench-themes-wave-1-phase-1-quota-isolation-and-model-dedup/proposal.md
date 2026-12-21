# Proposal

## Why

Multi-instance `quota` configurations pairing `window: "5h"` and `window: "weekly"` can currently display a weekly bucket inside the `5h` widget whenever quota payload keys omit hyphenated `-5h`/`-weekly` suffixes (causing `has_windowed` to fall back unfiltered) or carry non-hyphenated delimiters/metadata, while `QuotaWidget` active-model family detection misses bare Neon/Carbon/Helium/Hydrogen names and `ModelWidget` appends a redundant `(<effort>)` suffix when `display_name`/`id` already embeds effort (such as `"Gemini 4 Hydrogen (Low)"`).

## What Changes

- Update `src/widgets/catalog/budget.rs`:
  - Broaden `QuotaWidget` window classification (`split_bucket_window_suffix` / `classify_bucket_window`) to recognize case-insensitive `5h`/`5hr`/`5hour` and `weekly`/`7d`/`week` tokens across `-`, `_`, `/`, `:`, whitespace delimiters, bare keys, and optional `QuotaBucketPayload::extra` metadata (`window`, `period`, `interval`).
  - Broaden family prefix matching in `parse_known_bucket_key` and `select_active_model_bucket` across `-`, `_`, `/`, `:` delimiters, and extend `classify_model_family` to classify `"gemini"`, `"neon"`, `"carbon"`, `"helium"`, and `"hydrogen"` (case-insensitive) as `"gemini"`.
  - Enforce `FIVE_HOUR_MAX_RESET_SECS = 18_000` in `filter_buckets_by_window` (when `selection != "specific"`): reject buckets with `reset_in_seconds > Some(18_000)` under `window: "5h"` (retaining `None` and `<= 18_000` so live `3p-5h` and legacy `quota_buckets_and_cost.json` keep passing), and prefer `> 18_000` buckets under `window: "weekly"` on windowless payloads when any exist.
- Update `src/widgets/catalog/model.rs`:
  - Suppress appending duplicate `" (<effort>)"` in `ModelWidget::render` whenever the chosen model name already ends with a matching case-insensitive parenthesized full or abbreviated effort token (e.g., `"(Low)"` / `"(L)"` for `effort: "low"`).
- Add targeted unit and integration tests in `src/widgets/catalog/budget.rs`, `src/widgets/catalog/model.rs`, and `tests/widgets_model_budget.rs`.

## Capabilities

### New Capabilities
- None.

### Modified Capabilities
- `quota-window-and-family-modes`: Broaden window/family tokenization and metadata parsing, recognize Gemini Neon/Carbon/Helium/Hydrogen family names, and enforce the `reset_in_seconds <= 18_000` guard for `window: "5h"`.
- `widgets-model-context-and-budget`: Suppress duplicate trailing `(<effort>)` suffixes in `model` and reflect hardened `quota` window/family isolation.

## Impact

- **Parent Wave:** `openspec/changes/epic-2-workbench-themes-wave-1-quota-and-models/`
- **Depends on:** None (first phase of Wave 1).
- **Consumed by:** `epic-2-workbench-themes-wave-1-phase-2-google-model-mocks-and-snapshots` (relies on Gemini Neon/Carbon/Helium family matching and hardened `quota` behavior) and all downstream waves in `epic-2-workbench-themes`.
