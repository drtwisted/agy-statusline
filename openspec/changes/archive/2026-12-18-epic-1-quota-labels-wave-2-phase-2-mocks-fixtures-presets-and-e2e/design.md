# Design

## Context

See `proposal.md` for motivation and scope, and `openspec/changes/epic-1-quota-labels-wave-2-quota-modes/design.md` (Decisions D-001, D-004, D-005) for the settled Wave 2 contracts. Phase 1 (`epic-1-quota-labels-wave-2-phase-1-quota-window-family-and-labels`) is archived with `QuotaWidget`'s `window`, Gemini/3P family matching, single-mention `default_label`, and 4-mode `show_bucket_name` implementation live on `main`.

Remaining Wave 2 work in Phase 2:
1. `src/widgets/mocks.rs` still builds synthetic exact-model-ID quota maps (`gemini-2.5-pro`, `claude-sonnet-4-5`, `gemini-2.5-flash`) across all five `MockScenario` states.
2. `tests/fixtures/payloads/` has 11 legacy fixtures and no live-shape Antigravity 4-bucket fixture matching `agy-stdin.json`.
3. `render_inspector` in `src/tui/inspector.rs` does not surface `OptionDescriptor.description` or contextual notices anywhere inside the Property Inspector pane.

## Goals / Non-Goals

**Goals:**
- Switch `mock_quota` and all five `MockScenario` builders in `src/widgets/mocks.rs` to realistic 4-bucket Antigravity quota maps (`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`), naturally exercising both Gemini (`Idle`, `ToolConfirm`) and 3P (`Working`, `HighContext`, `Error`) families while keeping `Working`'s `3p-5h` at `0.68` (`4h30m`) so `detailed` preset golden snapshots stay stable.
- Add the 12th canonical replay fixture `tests/fixtures/payloads/antigravity_live_quota.json` (sanitized from `agy-stdin.json` without personal email) while preserving all 11 legacy fixtures untouched, register it in `tests/harness/mod.rs`, add its `tests/snapshots/replay_smoke/antigravity_live_quota.{status_line,title}.snap` snapshots, and update fixture-count assertions (`11 -> 12`) across test suites.
- Add a compact dimmed option description/notice footer to `render_inspector` in `src/tui/inspector.rs` when `area.height >= 6`, adapting footer height cleanly (`1..=3` rows depending on pane height and wrapped text length) without breaking hit-testing or short-viewport rendering.
- Verify mocks, fixtures, Inspector footer + dynamic `quota` default label badges, and piped CLI rendering against `antigravity_live_quota.json` end-to-end.

**Non-Goals:**
- Modifying `Config::default()` (`src/config/schema.rs`), `QuotaWidget` resolution logic in `src/widgets/catalog/budget.rs`, or any of the 11 legacy payload fixtures.

## Decisions

### Decision 1: Realistic 4-bucket Antigravity `MockScenario` values
- **Choice:** Replace `mock_quota` in `src/widgets/mocks.rs` with a helper building all four canonical Antigravity keys (`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`) with state-appropriate remaining fractions and distinct 5h vs weekly reset countdowns:
  - `Idle` (`gemini-2.5-pro`): `gemini-5h: 0.92 (4h30m)`, `gemini-weekly: 0.88 (5d)`, `3p-5h: 1.0 (5h)`, `3p-weekly: 0.95 (6d)`
  - `Working` (`claude-opus-4-1`): `gemini-5h: 0.84 (3h15m)`, `gemini-weekly: 0.79 (4d)`, `3p-5h: 0.68 (4h30m)`, `3p-weekly: 0.72 (5d)`
  - `ToolConfirm` (`gemini-2.5-pro`): `gemini-5h: 0.74 (2h45m)`, `gemini-weekly: 0.69 (3d12h)`, `3p-5h: 0.62 (4h)`, `3p-weekly: 0.80 (5d)`
  - `HighContext` (`claude-opus-4-1`): `gemini-5h: 0.71 (3h)`, `gemini-weekly: 0.65 (3d)`, `3p-5h: 0.24 (1h20m)`, `3p-weekly: 0.42 (2d)`
  - `Error` (`claude-sonnet-4-5`): `gemini-5h: 0.35 (1h)`, `gemini-weekly: 0.50 (2d)`, `3p-5h: 0.05 (18m)`, `3p-weekly: 0.12 (1d)`
- **Rationale:** Exercises both Gemini and 3P families, distinct 5h vs weekly windows, and Normal/Warning/Critical severities across scenarios while keeping `Working`'s active `3p-5h` value (`68% (4h30m)`) aligned with `preset_detailed_working_100.snap`.
- **Alternatives Considered:**
  - *Keep identical reset timers across 5h and weekly buckets:* Less realistic in TUI previews when toggling `window` between `5h` and `weekly`.

### Decision 2: Sanitized 12th canonical fixture `antigravity_live_quota.json`
- **Choice:** Create `tests/fixtures/payloads/antigravity_live_quota.json` reproducing the exact live Antigravity payload structure from `agy-stdin.json` (`model.id: "Gemini 4 Hydrogen (Low)"`, `product: "antigravity"`, `plan_tier: "Google AI Ultra"`, `terminal_width: 96`, and `quota` keys `3p-5h`, `3p-weekly`, `gemini-5h`, `gemini-weekly` with exact live fractions/resets) while replacing personal email/paths with canonical fixture values (`dev@example.com`, `/Users/shyguy/playground/agy-statusline`, `tests/fixtures/transcripts/valid_line1.jsonl`). Update `PAYLOAD_FIXTURES` in `tests/harness/mod.rs` to 12 entries, add `tests/snapshots/replay_smoke/antigravity_live_quota.{status_line,title}.snap`, and update the 11-fixture count assertions in `tests/replay_smoke.rs`, `tests/ingest_payload_and_demand.rs`, `tests/render_engine_integration.rs`, `tests/widgets_agent_session_env.rs`, `tests/widgets_model_budget.rs`, and `tests/widgets_git_layout_and_catalog.rs`.
- **Rationale:** Gives the replay corpus and CLI E2E tests a real live Antigravity 4-bucket fixture without leaking personal PII or altering any of the 11 legacy fixtures.
- **Alternatives Considered:**
  - *Copy `agy-stdin.json` verbatim with personal email and home transcript path:* Leaks personal email and machine-specific transcript path into versioned test fixtures.

### Decision 3: Adaptive compact dimmed option description/notice footer in `render_inspector`
- **Choice:** Add `inspector_row_hint(row: &InspectorRow, instance: Option<&WidgetInstance>, descriptor: Option<&WidgetDescriptor>) -> Option<String>` in `src/tui/inspector.rs`:
  - Option rows (`OptionBool`, `OptionEnum`, `OptionMultiSelectItem`, `OptionInt`, `OptionText`, `OptionGlyph`, `ColorSlot::Option`): look up `OptionDescriptor.description` by key in `descriptor.options`.
  - Common Styling (`CommonLabel`, `CommonLabelReset`, `Color*`, `CommonTriBool`, `CommonMerge`, `CommonPaddingInfo`, `CommonPriority`, `CommonNumberFormat*`), Actions, `HideConditionRow`, Title settings, and v2 slots: return concise contextual guidance (e.g., for `CommonLabel`: `"Override display label; submit empty text to hide default label (Reset restores default)."`).
  - In `render_inspector`, when `area.height >= 6` and a hint string is present, reserve `footer_h` adaptively (`1` row when `area.height < 8`, up to `2` rows when `area.height >= 8`, up to `3` rows when `area.height >= 12` and wrapped hint needs 3 lines for `area.width`), subtracting `footer_h` from `list_h` before computing `vis_rows`, clamping, and populating `row_rects`. Render the footer below the row list using `Paragraph::new(hint).style(Style::default().fg(Color::DarkGray).add_modifier(Modifier::DIM)).wrap(Wrap { trim: true })`.
- **Rationale:** Surfaces `OptionDescriptor.description` (including `quota.window`'s full 128-char notice without clipping on standard panes) directly in the editor while preserving exact `row_rects` hit-testing and degrading gracefully to 0 footer rows on ultra-short (`height < 6`) viewports.
- **Alternatives Considered:**
  - *Fixed 1-row footer always:* Clips longer option notices like `quota.window` on 40–50 column Inspector panes.
  - *Fixed 3-row footer always:* Wastes space on short descriptions and squeezes `list_h` on compact terminals.

## Risks / Trade-offs

- **[Adding a 12th fixture breaks tests hardcoding `11` fixtures]** → Explicitly update all 6 integration test files asserting `len() == 11` (`replay_smoke.rs`, `ingest_payload_and_demand.rs`, `render_engine_integration.rs`, `widgets_agent_session_env.rs`, `widgets_model_budget.rs`, `widgets_git_layout_and_catalog.rs`) alongside `tests/harness/mod.rs`.
- **[Reserving footer rows in `render_inspector` changes `last_visible_rows` slightly]** → Keep `footer_h = 0` when `area.height < 6` and compute `list_h` before `last_visible_rows` and `row_rects` so scrolling and mouse hit-testing remain 100% consistent across all existing TUI tests.
