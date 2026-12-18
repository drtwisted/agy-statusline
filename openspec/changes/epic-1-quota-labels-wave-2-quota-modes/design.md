# Design

## Context

See `proposal.md` for motivation and scope, `openspec/changes/epic-1-quota-labels/design.md` (Decisions D-001, D-003, D-004) for epic-level boundaries, and `openspec/specs/widget-configurable-labels/spec.md` for Wave 1's settled `WidgetInstance.label` and `Widget::default_label` contract.

Codebase audit of the current post-Wave-1 implementation (`src/widgets/catalog/budget.rs`, `src/widgets/mocks.rs`, `src/config/schema.rs`, `src/config/presets.rs`, `src/tui/inspector.rs`, and `tests/`) established four concrete constraints:
1. `QuotaWidget` currently has no `window` option, leaves `default_label` at `""`, only attempts exact/case-insensitive `model.id` matching before falling back to `pick_lowest_remaining`, and leaks raw bucket keys (`gemini-weekly: 75.7%`) under `show_bucket_name: "auto"` on fallback or `"all"` mode.
2. `Widget::default_label(&self, instance: &WidgetInstance) -> &'static str` (settled in Wave 1) already drives both `push_label_prefix` during rendering and the Property Inspector's Common Styling `label` `(default)` badge dynamically as widget options change.
3. All five `MockScenario` builders in `src/widgets/mocks.rs` emit synthetic exact-model-ID quota maps (`gemini-2.5-pro`, `claude-sonnet-4-5`, `gemini-2.5-flash`), while `Idle`/`ToolConfirm` use Gemini models and `Working`/`HighContext`/`Error` use Claude models—making them ideal for exercising both `gemini-*` and `3p-*` families once switched to the 4-bucket Antigravity payload shape.
4. `render_inspector` in `src/tui/inspector.rs` currently renders a 2-row live preview and a scrollable list of `InspectorRow` items without surfacing `OptionDescriptor.description` anywhere in the editor pane, so users need a compact dimmed notice footer to understand `quota`'s `window` behavior (`"any"` picking lowest remaining in active family; `"5h"`/`"weekly"` hiding if absent on windowed payloads).

## Goals / Non-Goals

**Goals:**
- Add orthogonal `window` (`"5h"` default, `"weekly"`, `"any"`) filtering and active-model family matching (`gemini-*` vs `3p-*`) to `QuotaWidget` while preserving 100% backward compatibility with legacy exact-model-ID payloads (`quota_buckets_and_cost.json`).
- Integrate `QuotaWidget::default_label` with Wave 1's label contract using single-mention window defaults (`"5h"`, `"7d"`, `"quota"`, `""`) and humanized multi-bucket tags, expanding `show_bucket_name` to `auto | human | raw | never` (aliasing legacy `"always"` to `"raw"`).
- Add a compact dimmed option description/notice footer to the TUI Property Inspector so option behavior notices (especially `quota.window`) are visible directly in the editor.
- Align all five `MockScenario` states with live 4-bucket Antigravity payloads, add a 12th canonical replay fixture (`antigravity_live_quota.json`) modeled on `agy-stdin.json` without breaking the 11 legacy fixtures, update the `detailed` preset golden snapshot, and verify TUI + CLI end-to-end.

**Non-Goals:**
- Changing `Config::default()`'s default widget list (remains uncluttered single-line without `quota`).
- Adding standalone `quota_5h` / `quota_weekly` widget types, `used %` inversion, inline progress bars, or format template strings (preserved as future additive extension seams).
- Modifying `schemaVersion: 1` serialization format or breaking existing `show_bucket_name: "always"` configs.

## Architecture & Quota Resolution Pipeline

```text
+-----------------------------------------------------------------------+
|  payload.quota (live: gemini-5h/weekly, 3p-5h/weekly | legacy: IDs)   |
+----------------------------------+------------------------------------+
                                   |
                                   v
+-----------------------------------------------------------------------+
|  1. Window Filter (options.window: "5h" | "weekly" | "any")           |
|     - selection == "specific"   --> bypass filter (search all keys)   |
|     - window == "any"           --> keep all buckets                  |
|     - payload has NO -5h/-weekly/-7d keys (legacy) --> keep all       |
|     - payload IS windowed       --> keep matching suffix only         |
|       (empty result -> Hidden / no_data; never mislabel weekly as 5h) |
+----------------------------------+------------------------------------+
                                   |
                                   v
+-----------------------------------------------------------------------+
|  2. Bucket Selection (options.selection)                              |
|     - specific        --> exact / ASCII-ci key match                  |
|     - lowest_remaining--> min non-disabled (deterministic key tie)    |
|     - all             --> sorted slice up to max_buckets              |
|     - active_model    --> (a) exact / ci model.id match               |
|                           (b) family prefix match (gemini-* vs 3p-*)  |
|                               from model.id -> display_name           |
|                               (lowest non-disabled within family)     |
|                           (c) fallback: lowest_remaining in pool      |
+----------------------------------+------------------------------------+
                                   |
                                   v
+-----------------------------------------------------------------------+
|  3. Single-Mention Outer Label & Per-Bucket Tags                      |
|     Outer label (Wave 1 resolve_widget_label / default_label):        |
|       - active_model / lowest_remaining: 5h->"5h", weekly->"7d",      |
|         any->"quota"                                                  |
|       - all: 5h->"5h", weekly->"7d", any->""                          |
|       - specific: bucket ends -5h->"5h", -weekly/-7d->"7d", else      |
|         "quota"                                                       |
|     Per-bucket tag (options.show_bucket_name):                        |
|       - auto  : off on single-bucket; in "all", family-only ("3P",    |
|                 "Gemini") for fixed window, full ("3P 5h", "Gemini 7d"|
|                 ) for window="any", raw key + ": " for unknown keys   |
|       - human : always full humanized tag ("Gemini 5h", "3P 7d", ...) |
|       - raw / always : always sanitized raw key + ": "                |
|       - never : suppressed everywhere                                 |
+-----------------------------------------------------------------------+
```

## Decisions

### Decision 1: Window suffix filtering, active-model family matching, and Inspector notice footer (D-001)
- **Choice:**
  - Classify bucket key windows by case-insensitive suffix: `-5h` -> `5h`, `-weekly` or `-7d` -> `weekly`, anything else -> uncategorized/legacy.
  - Bypass window filtering when `selection == "specific"`. When `window` is `"5h"` or `"weekly"`, filter to matching-window buckets if any key in `payload.quota` carries a recognized window suffix (returning `Hidden`/`no_data` if the requested window is absent so weekly quota is never mislabeled `"5h"`); if no key carries a window suffix (legacy payload), keep all buckets.
  - Under `selection == "active_model"`, try exact/case-insensitive `model.id` match first; then classify `model.id` (falling back to `model.display_name`) as `"gemini"` if it contains `"gemini"` (case-insensitive) or `"3p"` for any other non-empty model string, matching `<family>-*` buckets and choosing the lowest remaining non-disabled bucket when multiple buckets match (e.g., `window: "any"`); finally fall back to `pick_lowest_remaining` in the candidate pool when model metadata is absent or no family bucket exists.
  - Add a compact dimmed description/notice footer at the bottom of the TUI Property Inspector (`src/tui/inspector.rs`) rendering the selected option's `OptionDescriptor.description` (and contextual guidance for Common Styling rows), including a clear notice on `quota`'s `window` option explaining `"any"` lowest-remaining active-family selection and missing-window hiding.
- **Rationale:** Accurately reflects live Antigravity payloads without mislabeling missing windows, guarantees 100% backward compatibility with legacy exact-model-ID payloads, surfaces the tightest active-family limit under `window: "any"`, and communicates non-obvious selection/hiding behavior right inside the TUI editor.
- **Alternatives Considered:**
  - *Prefer `-5h` over `-weekly` under `window: "any"` + `active_model`:* Masks a tighter weekly limit when the user explicitly asks for `"any"`.
  - *Omit Inspector notice footer:* Leaves `OptionDescriptor.description` invisible in the TUI editor where users configure `window` and `selection`.

### Decision 2: Single-mention `QuotaWidget::default_label` and multi-bucket human tags (D-002)
- **Choice:**
  - Implement `QuotaWidget::default_label(&self, instance)` as:
    - `selection == "specific"`: `"5h"` if `options.bucket` ends with `-5h` (case-insensitive), `"7d"` if `-weekly` or `-7d`, else `"quota"`.
    - `selection == "all"`: `"5h"` for `window: "5h"`, `"7d"` for `window: "weekly"`, `""` for `window: "any"`.
    - `selection == "active_model"` or `"lowest_remaining"`: `"5h"` for `window: "5h"`, `"7d"` for `window: "weekly"`, `"quota"` for `window: "any"`.
  - Pair fixed-window `selection: "all"` (`"5h"` / `"7d"` outer default label) with family-only `auto` per-bucket tags (`"3P"`, `"Gemini"`), producing concise single-mention output such as `5h 3P 100% | Gemini 79.4% (0s)` and `7d 3P 100% | Gemini 75.7% (12h23m)`. Pair `selection: "all"` + `window: "any"` (`""` outer default label) with full `<Family> <Window>` tags (`3P 5h 100% | 3P 7d 100% | Gemini 5h 79.4% (0s)`). Unknown/legacy keys render as `<sanitized_key>: `.
  - Because the outer `"5h"` / `"7d"` flows through Wave 1's `WidgetInstance.label`, users can rename (`label: "lim"`) or hide (`label: ""`) it cleanly without touching `raw`.
- **Rationale:** Mentions the window once rather than repeating `5h` on every bucket, stays completely clear standalone, and keeps TUI Inspector `(default)` badges 100% synchronized with rendered output.
- **Alternatives Considered:**
  - *Omit outer label in `selection: "all"` and repeat `<Family> <Window>` on every bucket:* More verbose on narrow status bars (`3P 5h 100% | Gemini 5h 79.4%`).
  - *Omit window everywhere in `selection: "all"` + `window: "5h"`:* Renders `3P 100% | Gemini 79.4%`, leaving the time window ambiguous standalone.

### Decision 3: Four-mode `show_bucket_name` enum with legacy `"always"` alias (D-003)
- **Choice:** Expand `QUOTA_BUCKET_NAME_MODES` to four enum variants: `"auto"` (default), `"human"`, `"raw"`, and `"never"`. Accept legacy `"always"` at runtime as a transparent alias for `"raw"`.
  - `"auto"`: off on single-bucket modes (even on fallback); humanized tags in `selection: "all"` (family-only when window is fixed, `<Family> <Window>` when `window: "any"`, raw key + `": "` for unrecognized keys).
  - `"human"`: always emits full humanized `<Family> <Window>` tag (or sanitized key + `": "` for unrecognized keys) on both single-bucket and multi-bucket views.
  - `"raw"` (alias `"always"`): always emits sanitized raw payload key + `": "`.
  - `"never"`: suppresses per-bucket tags everywhere, including `selection: "all"`.
- **Rationale:** Satisfies the epic's no-raw-key-leak default while giving users explicit opt-in controls for humanized tags, raw debugging keys, and tag-free multi-bucket output without breaking existing `schemaVersion: 1` configs or tests using `"always"`.
- **Alternatives Considered:**
  - *Keep 3 enum variants (`auto`, `always`, `never`):* Prevents users from explicitly opting into humanized bucket tags on single-bucket or fixed-window displays.

### Decision 4: Real-shape 4-bucket `MockScenario`, 12th live replay fixture, and stable `Config::default()` (D-004)
- **Choice:**
  - Update `mock_quota` and all five `MockScenario` builders in `src/widgets/mocks.rs` to populate all four real Antigravity buckets (`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`) with state-appropriate remaining fractions and reset timers (keeping `Idle`/`ToolConfirm` on Gemini models and `Working`/`HighContext`/`Error` on Claude/3P models so both families are exercised across scenarios).
  - Preserve all 11 existing legacy fixtures under `tests/fixtures/payloads/` (including `quota_buckets_and_cost.json`) untouched, and add a 12th canonical fixture `antigravity_live_quota.json` modeled on `agy-stdin.json` (plus its `replay_smoke` golden snapshots and `tests/harness/mod.rs` registration).
  - Keep `Config::default()` (`src/config/schema.rs`) unchanged; let the `detailed` preset (`src/config/presets.rs`) continue using default `WidgetInstance::new(widget_ids::QUOTA)` (which now defaults to `window: "5h"`, updating `tests/snapshots/render_engine/preset_detailed_working_100.snap` from `68% (4h30m)` to `5h 68% (4h30m)`).
- **Rationale:** Makes Workbench TUI previews and `agy-statusline preview` realistic for live Antigravity payloads while keeping legacy exact-ID regression tests intact and avoiding unnecessary churn across default-config snapshots.
- **Alternatives Considered:**
  - *Replace `quota_buckets_and_cost.json` in place:* Weakens regression testing for legacy exact-model-ID payloads.
  - *Add `quota` to `Config::default()`:* Crowds the single-line default bar and breaks every default-layout snapshot without user demand.

### Decision 5: Atomic two-phase decomposition for Wave 2 (D-005)
- **Choice:** Split delivery into two sequential, independently testable Tier 3 phases under `epic-1-quota-labels-wave-2`:
  1. `epic-1-quota-labels-wave-2-phase-1-quota-window-family-and-labels` — `QuotaWidget` `window` option, suffix & Gemini/3P family resolution with legacy exact-ID fallback, single-mention `default_label`, 4-mode `show_bucket_name` (`auto`/`human`/`raw`/`never` + legacy `"always"` alias), updated `QUOTA_OPTIONS` descriptions, and comprehensive unit/integration tests in `tests/widgets_model_budget.rs`.
  2. `epic-1-quota-labels-wave-2-phase-2-mocks-fixtures-presets-and-e2e` — 4-bucket real-shape `MockScenario` overhaul in `src/widgets/mocks.rs`, 12th canonical replay fixture `antigravity_live_quota.json` + harness/replay updates, `detailed` preset golden snapshot update, TUI Property Inspector dimmed option description/notice footer in `src/tui/inspector.rs`, and TUI/CLI E2E verification.
- **Rationale:** Separates core `QuotaWidget` domain/rendering semantics (Phase 1) from cross-cutting mocks, fixtures, golden snapshots, Inspector footer UI, and E2E suites (Phase 2), keeping each diff focused and green at every phase boundary.
- **Alternatives Considered:**
  - *Single monolithic phase:* Combines core widget resolution, mock overhaul, 12th fixture, Inspector UI layout, and E2E tests into one oversized change.
  - *Three phases separating the Inspector footer:* Unnecessary ceremony for a compact Inspector footer that pairs naturally with Wave 2's TUI Inspector verification.

## Risks / Trade-offs

- **[Adding default `"5h"` label to `QuotaWidget` changes existing Phase 1 test expectations on `quota_buckets_and_cost.json` and `preset_detailed_working_100.snap`]** → Explicitly update `tests/widgets_model_budget.rs` in Phase 1 (covering default `"5h"`, explicit `label: ""`, and legacy exact-ID fallback) and update `preset_detailed_working_100.snap` in Phase 1/2 so `cargo test` passes cleanly at every phase boundary.
- **[Adding a 12th fixture updates `PAYLOAD_FIXTURES` length asserted by `tests/replay_smoke.rs` (`assert_eq!(names.len(), 11)`)]** → Update `tests/harness/mod.rs`, `tests/replay_smoke.rs` (count 12 + assertions on `antigravity_live_quota.json`), and add its `.default.snap` / `.title.snap` replay snapshots cleanly in Phase 2.
- **[Reserving a footer row in `render_inspector` reduces `list_h` by 1–2 rows on short terminals]** → Only reserve the hint/notice footer when `area.height >= 6` (falling back gracefully on ultra-short terminals) and verify all existing `src/tui/inspector.rs` and `tests/tui_*.rs` geometry/hit-test assertions remain green.
- **[Humanized tag formatting for future unknown Antigravity families (e.g., `enterprise-5h`)]** → Parse known families (`gemini` -> `"Gemini"`, `3p` -> `"3P"`) and known windows (`5h` -> `"5h"`, `weekly`/`7d` -> `"7d"`); preserve sanitized raw key with `": "` for unrecognized keys so novel payload formats degrade cleanly without panicking or dropping information.
