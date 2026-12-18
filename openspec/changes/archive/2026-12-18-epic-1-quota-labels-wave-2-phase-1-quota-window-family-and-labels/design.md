# Design

## Context

See `proposal.md` for motivation and scope, and `openspec/changes/epic-1-quota-labels-wave-2-quota-modes/design.md` (Decisions D-001, D-002, D-003, D-005) for the settled Wave 2 contracts.

Currently in `src/widgets/catalog/budget.rs`:
- `QuotaWidget` has no `window` option, leaves `default_label` at `""`, only attempts exact/case-insensitive `model.id` matching before falling back to `pick_lowest_remaining`, and shows raw sanitized keys (`<key>: `) under `show_bucket_name: "auto"` on single-bucket fallback or `selection: "all"`.
- `Widget::default_label(&self, instance: &WidgetInstance) -> &'static str` and `push_label_prefix` (settled in Wave 1) already resolve outer labels (`WidgetInstance.label` > legacy `options.label` > `default_label`), suppress labels in `raw`/`minimalist` mode, and drive the TUI Property Inspector's `(default)` badge dynamically.

## Goals / Non-Goals

**Goals:**
- Add orthogonal `window` (`"5h"` default, `"weekly"`, `"any"`) option descriptor and window suffix filtering (`-5h`, `-weekly`/`-7d`, case-insensitive) with legacy windowless passthrough and missing-window `Hidden` (`no_data`) behavior.
- Add Gemini/3P active-model family matching (`model.id` fallback to `model.display_name`) between exact-ID lookup and lowest-remaining fallback.
- Implement single-mention `QuotaWidget::default_label` and 4-mode `show_bucket_name` (`"auto"`, `"human"`, `"raw"`, `"never"`, aliasing legacy `"always"` to `"raw"`) with humanized family/window bucket tags.
- Keep `cargo test` green across unit, integration, and `detailed` preset golden snapshot checks at the Phase 1 boundary.

**Non-Goals:**
- Updating `MockScenario` payloads in `src/widgets/mocks.rs`, adding the 12th replay fixture, or modifying `src/tui/inspector.rs` (deferred to Phase 2).
- Changing `Config::default()` or adding new dependencies.

## Decisions

### Decision 1: Window classification, filtering, and family resolution helpers
- **Choice:** Introduce small pure helpers in `src/widgets/catalog/budget.rs`:
  - `QuotaWindow` enum (`FiveHour`, `Weekly`) and `classify_bucket_window(key: &str) -> Option<QuotaWindow>` checking ASCII case-insensitive suffix `-5h` -> `FiveHour`, `-weekly` or `-7d` -> `Weekly`.
  - `filter_buckets_by_window<'a>(buckets: &[NormalizedBucket<'a>], selection: &str, window: &str) -> Vec<NormalizedBucket<'a>>`: returns all buckets when `selection == "specific"`, `window == "any"`, or no bucket in `buckets` has `classify_bucket_window(b.key).is_some()`; otherwise keeps only buckets whose classified window matches `"5h"` (`FiveHour`) or `"weekly"` (`Weekly`).
  - `classify_model_family(model: Option<&ModelPayload>) -> Option<&'static str>`: reads `clean_non_empty(m.id.as_deref())` falling back to `clean_non_empty(m.display_name.as_deref())`; returns `Some("gemini")` when lowercase contains `"gemini"`, else `Some("3p")`; returns `None` when both are absent/blank.
  - Under `selection == "active_model"`, search `candidates` in order: (1) exact/ASCII-ci `model.id` match via `find_bucket`, (2) all buckets whose key starts with `<family>-` (ASCII case-insensitive) choosing `pick_lowest_remaining(&family_buckets)`, (3) `pick_lowest_remaining(&candidates)`.
- **Rationale:** Pure, deterministic helpers keep `QuotaWidget::render` readable, guarantee zero false `"5h"` mislabeling on weekly-only windowed payloads, and preserve 100% legacy compatibility on exact-ID payloads.
- **Alternatives Considered:**
  - *Regex matching for suffixes/families:* Unnecessary dependency/overhead when ASCII case-insensitive prefix/suffix checks cover the entire contract cleanly.

### Decision 2: Single-mention `default_label` and per-bucket tag formatting
- **Choice:**
  - `QuotaWidget::default_label(&self, instance)`:
    - Reads `selection` (`active_model` default) and `window` (`5h` default) via `OptionBag::from_instance(instance)`.
    - `"specific"` -> inspect `clean_non_empty(bag.get_non_empty_str("bucket"))`: `FiveHour` -> `"5h"`, `Weekly` -> `"7d"`, else `"quota"`.
    - `"all"` -> `"5h"` -> `"5h"`, `"weekly"` -> `"7d"`, `"any"` -> `""`.
    - `"active_model"` / `"lowest_remaining"` -> `"5h"` -> `"5h"`, `"weekly"` -> `"7d"`, `"any"` -> `"quota"`.
  - Parse `show_bucket_name` by checking exact values `"auto"`, `"human"`, `"raw"`, `"never"`, plus legacy `"always"` mapped to `"raw"` (defaulting unknown values to `"auto"`).
  - Add `parse_known_bucket_key(key: &str) -> Option<(&'static str, QuotaWindow)>` recognizing ASCII-ci `gemini` -> `"Gemini"` and `3p` -> `"3P"` paired with `FiveHour` (`"5h"`) or `Weekly` (`"7d"`).
  - Per-bucket prefix formatting:
    - `"never"` -> none.
    - `"raw"` (and legacy `"always"`) -> `OutputSpan::label(format!("{clean_key}: "))`.
    - `"human"` -> if known `(family, win)` emit `OutputSpan::label(format!("{family} {}", win.short_label()))` + `OutputSpan::normal(" ")`; else `OutputSpan::label(format!("{clean_key}: "))`.
    - `"auto"` -> if `selection != "all"`, none (even on fallback); if `selection == "all"`, for known `(family, win)` emit `OutputSpan::label(family)` + `OutputSpan::normal(" ")` when `window` is `"5h"` or `"weekly"`, or `OutputSpan::label(format!("{family} {}", win.short_label()))` + `OutputSpan::normal(" ")` when `window == "any"`, and for unrecognized keys emit `OutputSpan::label(format!("{clean_key}: "))`.
- **Rationale:** Delivers concise single-mention output (`5h 3P 100% | Gemini 79.4% (0s)`) with consistent `SpanRole::Label` styling, zero raw-key leakage by default, and full backward compatibility for `"always"` and legacy keys.
- **Alternatives Considered:**
  - *Include trailing space inside `OutputSpan::label`:* Separating `OutputSpan::label(tag)` + `OutputSpan::normal(" ")` matches Wave 1's `push_label_prefix` span convention cleanly.

### Decision 3: Phase-boundary snapshot alignment
- **Choice:** Update `tests/snapshots/render_engine/preset_detailed_working_100.snap` in Phase 1 to reflect the new default `"5h"` label (`5h 68% (4h30m)`) on the current `MockScenario::Working` payload, and update Phase 1's existing `QuotaWidget` unit/integration tests alongside new Wave 2 coverage.
- **Rationale:** Ensures `cargo test` (including `render_engine_integration`) is 100% green at the Phase 1 boundary before Phase 2 overhauls `MockScenario`.
- **Alternatives Considered:**
  - *Defer snapshot update to Phase 2:* Would leave `cargo test --test render_engine_integration` red at the end of Phase 1.

## Risks / Trade-offs

- **[`QUOTA_OPTIONS` ordering and description text]** → Place `window` immediately after `selection` (or right before `selection` — placing `window` right after `ICON_OPTION` or right after `selection` keeps related selectors grouped; placing `window` right after `selection` preserves existing option ergonomics while surfacing it prominently in the Inspector). Include clear behavioral guidance in `window`'s `description` (`"5h"`/`"weekly"` filter matching windows and hide if absent on windowed payloads; `"any"` picks lowest remaining in active family) so Phase 2's Inspector footer displays it verbatim.
- **[Legacy `"always"` alias parsing]** → `OptionBag::get_enum` only accepts slices passed to it; passing `&["auto", "human", "raw", "always", "never"]` and normalizing `"always" => "raw"` ensures `"always"` is accepted cleanly without exposing `"always"` as a duplicate variant in `QUOTA_BUCKET_NAME_MODES`.
