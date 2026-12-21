# Design

## Context

See `proposal.md` for motivation and `openspec/changes/epic-2-workbench-themes-wave-1-quota-and-models/design.md` (Decision 1) for the parent wave contract.

In `src/widgets/catalog/budget.rs`, `QuotaWidget` currently:
- Only recognizes hyphenated `-5h`, `-weekly`, and `-7d` suffixes in `split_bucket_window_suffix`.
- Ignores optional `QuotaBucketPayload::extra` metadata fields (`window`, `period`, `interval`).
- Only checks `"gemini-"` and `"3p-"` prefixes in `select_active_model_bucket` and only matches `"gemini"` in `classify_model_family`.
- Falls back to returning all buckets unfiltered when `has_windowed == false`, even when a bucket's `reset_in_seconds` exceeds `18_000` (> 5 hours).

In `src/widgets/catalog/model.rs`, `ModelWidget::render` unconditionally appends `" (<effort>)"` whenever `show_effort` is true and `model.effort` is non-empty, producing duplicated tags like `"Gemini 4 Hydrogen (Low) (low)"` or `"Gemini 4 Hydrogen (Low) (L)"`.

## Goals / Non-Goals

**Goals:**
- Broaden `QuotaWidget` window token recognition across delimiters (`-`, `_`, `/`, `:`, space), bare keys (`5h`/`5hr`/`5hour`, `weekly`/`7d`/`week`), and `QuotaBucketPayload::extra` metadata (`window`, `period`, `interval`).
- Recognize `"gemini"`, `"neon"`, `"carbon"`, `"helium"`, and `"hydrogen"` (case-insensitive) as `"gemini"` family models, and match `gemini`/`3p` bucket family prefixes across `-`, `_`, `/`, and `:` delimiters.
- Enforce `FIVE_HOUR_MAX_RESET_SECS = 18_000` in `filter_buckets_by_window` (when `selection != "specific"`) while preserving `reset_in_seconds: None` (live `3p-5h`) and legacy `<= 18_000s` fixtures (`quota_buckets_and_cost.json`).
- Suppress duplicate trailing parenthesized effort tags in `ModelWidget::render` for both full (`short_effort = false`) and abbreviated (`short_effort = true`) forms.

**Non-Goals:**
- Modifying `src/widgets/mocks.rs` or mock-driven `tests/snapshots/render_engine/preset_*` golden snapshots (handled in Phase 2).
- Modifying any of the 11 legacy replay fixtures or their snapshots (only `tests/snapshots/replay_smoke/antigravity_live_quota.{status_line,title}.snap` are refreshed because `antigravity_live_quota.json` carries `"Gemini 4 Hydrogen (Low)"` + `"effort": "low"`).
- Touching `src/host/` or `src/tui/` (handled in Phase 3).
- Changing `QuotaBucketPayload` serde schema (already captures `extra: BTreeMap<String, Value>`).

## Decisions

### Decision 1: Unified Key + Metadata Window Classification & `18_000s` Guard
- **Choice:**
  - Define `const FIVE_HOUR_MAX_RESET_SECS: u64 = 18_000;` in `src/widgets/catalog/budget.rs`.
  - Add `classify_window_token(token: &str) -> Option<QuotaWindow>` recognizing case-insensitive `"5h" | "5hr" | "5hour"` as `QuotaWindow::FiveHour` and `"weekly" | "7d" | "week"` as `QuotaWindow::Weekly`.
  - Update `split_bucket_window_suffix(key: &str) -> Option<(&str, QuotaWindow)>` to:
    1. Trim `key`.
    2. Check if the entire trimmed key is a bare window token (`classify_window_token(trimmed)` -> returns `("", window)`).
    3. Otherwise find the last delimiter in `['-', '_', '/', ':', ' ', '\t']` and classify the trailing token via `classify_window_token`; if matched, return `(prefix_trimmed_of_trailing_delimiters, window)`.
  - Add `classify_bucket_extra_window(extra: &BTreeMap<String, serde_json::Value>) -> Option<QuotaWindow>` inspecting `"window"`, `"period"`, and `"interval"` string values (checking `classify_window_token` directly and `split_bucket_window_suffix` as fallback).
  - Store `window: Option<QuotaWindow>` on `NormalizedBucket<'a>` resolved via `classify_bucket_window_key(key).or_else(|| classify_bucket_extra_window(&payload.extra))`.
  - In `filter_buckets_by_window`:
    - Return `buckets.to_vec()` untouched when `selection == "specific"` or `window == "any"`.
    - Compute `has_windowed = buckets.iter().any(|b| b.window.is_some())`.
    - When `has_windowed`:
      - `"5h"`: retain `b.window == Some(QuotaWindow::FiveHour) && b.reset_in_seconds.is_none_or(|s| s <= FIVE_HOUR_MAX_RESET_SECS)`.
      - `"weekly"`: retain `b.window == Some(QuotaWindow::Weekly)`.
    - When `!has_windowed`:
      - `"5h"`: retain `b.reset_in_seconds.is_none_or(|s| s <= FIVE_HOUR_MAX_RESET_SECS)`.
      - `"weekly"`: if any bucket has `b.reset_in_seconds.is_some_and(|s| s > FIVE_HOUR_MAX_RESET_SECS)`, retain only those; otherwise retain all buckets (legacy fallback).
- **Rationale:** Covers delimited keys, bare keys, and metadata-tagged keys consistently while preventing any `> 18_000s` bucket from leaking into a `"5h"` widget.

### Decision 2: Broadened Family Prefix & Gemini Model Lineup Recognition
- **Choice:**
  - Extend `classify_model_family` to match `"gemini"`, `"neon"`, `"carbon"`, `"helium"`, and `"hydrogen"` (case-insensitive) against `model.id` (falling back to `model.display_name`) as `"gemini"`, and any other non-empty name as `"3p"`.
  - Add `bucket_matches_family(key: &str, family: &str) -> bool` matching exact `key.trim().eq_ignore_ascii_case(family)` or `starts_with_ascii_ignore_case(trimmed, family)` followed immediately by one of `['-', '_', '/', ':', ' ']`.
  - Update `parse_known_bucket_key` (and `push_humanized_bucket_tag` using `NormalizedBucket`) so `gemini_5h`, `3p/weekly`, `gemini:7d`, etc., resolve to `("Gemini", FiveHour)` / `("3P", Weekly)` cleanly.
- **Rationale:** Ensures `active_model` and humanized tags work identically across hyphenated and non-hyphenated keys and for bare Neon/Carbon/Helium/Hydrogen names.

### Decision 3: Case-Insensitive Trailing Effort Deduplication in `ModelWidget`
- **Choice:** Add `has_trailing_effort_suffix(name: &str, effort: &str) -> bool` in `src/widgets/catalog/model.rs`:
  - Trim `name`; require it ends with `')'` and find the matching last `'('` segment `inner = between.trim()`.
  - Compare `inner` case-insensitively against `effort.trim()` AND against `abbreviate_effort(effort)` (and canonical alias equivalences such as `"med"` <-> `"medium"`, `"max"` <-> `"xhigh"`, `"min"` <-> `"minimal"`, `"off"` <-> `"none"` by comparing `abbreviate_effort(inner).eq_ignore_ascii_case(&abbreviate_effort(effort))` when `inner` is a recognized effort token, or `inner.eq_ignore_ascii_case(effort.trim())`).
  - When `has_trailing_effort_suffix(&name, &effort)` returns `true`, skip pushing `" (<effort_text>)"`.
- **Rationale:** Handles `"Gemini 4 Hydrogen (Low)"` with `effort: "low"` (whether `short_effort` is `false` or `true`), `"Gemini Carbon (M)"` with `effort: "medium"`, and avoids false positives on unrelated parenthesized suffixes like `"Gemini Pro (Preview)"` with `effort: "high"`.

## Risks / Trade-offs

- **[Unrelated parenthesized model suffixes like `"Model (Preview)"`]** → Only suppress appending effort when the trailing parenthesized token matches the active `effort` string or shares the same canonical recognized effort tier (`abbreviate_effort` match restricted to known effort tokens), never for arbitrary parenthesized text.
- **[Legacy `quota_buckets_and_cost.json` fixture with `reset_in_seconds: 16_200` and live `3p-5h` with `reset_in_seconds: None`]** → `is_none_or(|s| s <= 18_000)` explicitly preserves both.
