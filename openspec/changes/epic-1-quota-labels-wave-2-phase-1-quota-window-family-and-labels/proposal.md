# Proposal

## Why

`QuotaWidget` in `src/widgets/catalog/budget.rs` still performs exact-`model.id` lookup only, falls back to `lowest_remaining` across unrelated rate-limit windows (often selecting `gemini-weekly` instead of the active `gemini-5h` window), leaves `default_label` empty, and leaks raw JSON bucket keys (`gemini-weekly: 75.7%`) under default `show_bucket_name: "auto"` on fallback and multi-bucket `"all"` views. Wave 2 Phase 1 implements the settled Wave 2 quota resolution, single-mention human default labels, and 4-mode `show_bucket_name` contract on top of Wave 1's `WidgetInstance.label` API.

## What Changes

- Update `src/widgets/catalog/budget.rs` (`QuotaWidget`, `QUOTA_OPTIONS`, helpers):
  - Add orthogonal `window` `OptionDescriptor` (`"5h"` default, `"weekly"`, `"any"`) with clear behavior description suitable for TUI Inspector display (`"5h"`/`"weekly"` filter matching windows and hide if absent on windowed payloads; `"any"` picks lowest remaining in active family).
  - Implement case-insensitive window suffix classification (`-5h`, `-weekly`/`-7d`), bypassing window filtering for `selection: "specific"`, retaining all buckets on legacy windowless payloads, and returning `Hidden` (`no_data`) when a windowed payload lacks the requested window.
  - Upgrade `selection: "active_model"` to try exact/ASCII-ci `model.id` match first, then classify `model.id` (falling back to `model.display_name`) into `"gemini"` (contains `"gemini"`, case-insensitive) vs `"3p"` (any other non-empty model string) and pick the lowest-remaining non-disabled bucket within that family, falling back to `pick_lowest_remaining` in the candidate pool when model metadata is absent or unmatched.
  - Implement `QuotaWidget::default_label(&self, instance)` with single-mention semantics: `"5h"` / `"7d"` for `window: "5h"` / `"weekly"` across `active_model`, `lowest_remaining`, and `all`; `""` for `all` + `window: "any"`; `"quota"` for single-bucket `window: "any"`; and suffix-derived `"5h"` / `"7d"` / `"quota"` for `specific`.
  - Expand `show_bucket_name` to four enum variants (`"auto"` default, `"human"`, `"raw"`, `"never"`) with legacy `"always"` accepted transparently as an alias for `"raw"`; humanize known `<family>-<window>` keys (family-only `"3P"` / `"Gemini"` in fixed-window `"all"` under `"auto"`, full `"3P 5h"` / `"Gemini 7d"` in `"any"` or `"human"`, raw sanitized key + `": "` for unrecognized keys or `"raw"`).
- Update `tests/widgets_model_budget.rs` (and `tests/snapshots/render_engine/preset_detailed_working_100.snap` if affected by the new `"5h"` default label) with thorough unit and integration coverage for live Antigravity payloads, legacy exact-ID fallback, single-mention `"all"` formatting, `show_bucket_name` modes (including `"always"` alias), `label: ""` hiding, and `raw` mode suppression.

## Capabilities

### New Capabilities
- `quota-window-and-family-modes`: Orthogonal `window` filtering, active-model Gemini/3P family resolution with exact-ID legacy fallback, single-mention human default labels, and 4-mode `show_bucket_name` behavior.

### Modified Capabilities
- `widgets-model-context-and-budget`: Extend `Dynamic multi-bucket quota widget (A7)` with `window` modes, Gemini/3P family matching, single-mention human default labels, and humanized multi-bucket tags.

## Impact

- **Parent wave:** `openspec/changes/epic-1-quota-labels-wave-2-quota-modes/` (Decisions D-001, D-002, D-003, D-005)
- **Depends on:** `epic-1-quota-labels-wave-1-widget-labels` (archived; settled `Widget::default_label` and `resolve_widget_label` API)
- **Consumed by:** `epic-1-quota-labels-wave-2-phase-2-mocks-fixtures-presets-and-e2e` and all CLI/TUI statusline consumers
