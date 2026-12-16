# Design

## Context

See `proposal.md` for motivation and scope, and `openspec/changes/epic-1-quota-labels-wave-1-widget-labels/design.md` (Decisions D-001, D-002, D-003, D-005) for Wave 1's settled architecture.

Phase 1 (`epic-1-quota-labels-wave-1-phase-1-label-schema-and-contract`, archived) already landed:
- `WidgetInstance.label: Option<String>` and `.with_label(...)` in `src/config/schema.rs`.
- `WidgetCapabilities.supports_label: bool` (default `false` in `WidgetCapabilities::NONE`), `Widget::default_label(&self, _instance) -> &'static str` (default `""`), `resolve_widget_label`, and `push_label_prefix` in `src/widgets/contract.rs` (re-exported from `src/widgets/catalog/mod.rs`).

Currently all 33 built-in widgets across `src/widgets/catalog/{agent,budget,env,git,layout,model,modes,session}.rs` still have `supports_label: false` (via `..WidgetCapabilities::NONE`), several hardcode non-configurable prefixes (`"sub "`, `"RAM "`, `"wt "`, `"tok "`, `"in "`, `"out "`, `"cached "`), `context_window` and `session_clock` still publish per-widget `options.label` descriptors and read `options["label"]` ad hoc, and `cli_version`/`quota` do not yet integrate `push_label_prefix`.

## Goals / Non-Goals

**Goals:**
- Uniformly adopt `supports_label: true` and `push_label_prefix(self, &mut spans, instance, globals)` across all 27 built-in data widgets in `src/widgets/catalog/*.rs`.
- Implement `Widget::default_label` for the 5 non-empty-default widgets (`context_window`, `memory`, `subagents`, `git_worktree`, and mode-aware `tokens`).
- Retire duplicate `options.label` entries from `CONTEXT_WINDOW_OPTIONS` and `SESSION_CLOCK_OPTIONS` while keeping legacy `options["label"]` runtime fallback through `push_label_prefix`.
- Enforce exact Wave 1 precedence rules for `cli_version` (`label` over `show_product`) and `quota` (explicit `label` suppresses single-bucket auto raw bucket key while keeping Wave 5 defaults intact).
- Keep all 6 content/layout widgets (`tool_confirmation`, `link`, `custom_text`, `custom_symbol`, `separator`, `flex_spacer`) at `supports_label: false` without breaking `tool_confirmation` / `link` primary content semantics.
- Cover all 33 widgets with exhaustive unit and integration tests.

**Non-Goals:**
- TUI Property Inspector `CommonLabel` / `[Reset label]` rows and `OptionText` empty-string persistence fix (Phase 3: `epic-1-quota-labels-wave-1-phase-3-inspector-label-and-empty-override`).
- Wave 2 `quota` `window` (`5h`/`weekly`/`any`), Gemini/3P family matching, and quota default labels `"5h"`/`"7d"`/`"quota"`.
- Changes to `src/config/schema.rs`, `src/widgets/contract.rs`, or `src/render/`.

## Decisions

### Decision 1: Uniform span emission order (`icon` → `label` → widget content)
- **Choice:** Every one of the 27 data widgets invokes `push_label_prefix(self, &mut spans, instance, globals)` immediately after `push_icon_prefix(&mut spans, bag, raw_mode)` and before any widget-specific indicators or values.
- **Rationale:** Guarantees consistent visual ordering (`[icon ] [label ] [content]`) across the entire catalog, emits normalized `(SpanRole::Label, label)` + `(SpanRole::Normal, " ")` spans identical to `resolve_widget_label` / `push_label_prefix` contract tests, and automatically inherits `effective_raw`, ASCII control sanitization, legacy `options["label"]` fallback, and explicit `Some("")` suppression.
- **Alternatives Considered:**
  - *Widget-specific trailing-space `OutputSpan::label("foo ")` spans:* Duplicates formatting logic and causes trailing spaces to carry `SpanRole::Label` styling inconsistently with `push_label_prefix`.

### Decision 2: Exact `cli_version` and `quota` precedence integration
- **Choice:**
  - In `CliVersionWidget::render`: call `push_label_prefix(self, &mut spans, instance, globals)`. Only emit the opt-in `show_product` prefix when `!raw_mode && !has_explicit_label_override(instance) && bag.get_bool("show_product", false)` (where `has_explicit_label_override` is `instance.label.is_some() || instance.options.get("label").and_then(serde_json::Value::as_str).is_some()`). When `show_product` emits, emit `OutputSpan::label(prod)` + `OutputSpan::normal(" ")`.
  - In `QuotaWidget::render`: call `push_label_prefix(self, &mut spans, instance, globals)` right after `push_icon_prefix`. When `has_explicit_label_override(instance)` is true, `selected.len() == 1`, and `show_bucket_name == "auto"`, set `include_name = false` so explicit `WidgetInstance.label` (or legacy `options.label`) replaces the single-bucket `active_model` fallback bucket key (`5h 42%` instead of `5h gemini-2.5-pro: 42%`), while leaving `selection == "all"`, `show_bucket_name == "always"`, and all Wave 5 `label = None` cases unchanged.
- **Rationale:** Prevents duplicate prefixes (`agy antigravity-cli v2.4.0` or `5h gemini-2.5-pro: 42%`), ensures `WidgetInstance.label = Some("")` cleanly suppresses opt-in `show_product` and auto fallback bucket keys, and preserves 100% compatibility with existing Wave 5 tests until Wave 2 replaces quota matching.
- **Alternatives Considered:**
  - *Always emitting `show_product` alongside `WidgetInstance.label`:* Produces redundant double prefixes and violates Wave 1 Decision D-002.
  - *Suppressing `quota` bucket keys even in `selection == "all"` mode:* Makes multi-bucket output ambiguous (`Q 80% | 40%`).

### Decision 3: Catalog grouping and verification boundaries
- **Choice:** Organize edits across the 8 domain modules under `src/widgets/catalog/` grouped by natural test boundaries:
  1. Agent, Modes, Session, Env (`agent.rs`, `modes.rs`, `session.rs`, `env.rs`) -> verified by `cargo test --lib widgets::catalog` & `cargo test --test widgets_agent_session_env`.
  2. Model & Budget (`model.rs`, `budget.rs`) -> verified by `cargo test --lib widgets::catalog` & `cargo test --test widgets_model_budget`.
  3. Git & Layout (`git.rs`, `layout.rs`) -> verified by `cargo test --lib widgets::catalog` & `cargo test --test widgets_git_layout_and_catalog` (including a full 33-widget registry audit test).
- **Rationale:** Matches existing integration test suite boundaries (`widgets_agent_session_env`, `widgets_model_budget`, `widgets_git_layout_and_catalog`) and enables clean parallel implementation tracks with zero overlapping files.
- **Alternatives Considered:**
  - *Single monolithic test in one file:* Splits coverage away from each domain's established integration suite.

## Risks / Trade-offs

- **[Span split change from single `OutputSpan::label("ctx ")` to `OutputSpan::label("ctx")` + `OutputSpan::normal(" ")`]** → `plain_text()` is byte-for-byte identical (`"ctx 36.8%"`, `"RAM 12.0GiB/32.0GiB"`, `"sub 1/2"`, `"wt wt-wave5 (2)"`, `"tok 88.2k"`). Audit any existing unit/integration tests indexing into `spans[...]` directly and update if needed.
- **[Retiring `options.label` from `CONTEXT_WINDOW_OPTIONS` and `SESSION_CLOCK_OPTIONS`]** → Verified no existing TUI Inspector test relies on `OptionText` on `context_window` or `session_clock` (`src/tui/inspector.rs` uses `CUSTOM_TEXT`). Run full `cargo test` to confirm zero regressions across TUI/CLI/render suites.
- **[Helper duplication for `has_explicit_label_override` between `session.rs` and `budget.rs`]** → Add a small `pub(crate) fn has_explicit_label_override(instance: &WidgetInstance) -> bool` helper in `src/widgets/catalog/mod.rs` (or inline cleanly in both modules if keeping `mod.rs` untouched to avoid parallel file overlap—inline 2-line check keeps `session.rs` and `budget.rs` strictly disjoint!).
