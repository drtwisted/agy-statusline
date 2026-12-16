# Design

## Context

See `proposal.md` for motivation and scope, and `openspec/changes/epic-1-quota-labels-wave-1-widget-labels/design.md` (Decisions D-001 and D-005) for Wave 1's architecture and phase boundaries.

Codebase inspection confirms:
- `WidgetInstance` in `src/config/schema.rs` currently lacks a top-level `label` field; only one test struct literal (`full_v1_config_round_trip_and_json_naming` in `src/config/schema.rs`) omits `..WidgetInstance::new(...)`.
- `WidgetCapabilities` in `src/widgets/contract.rs` defines `pub const NONE: Self`; all 33 built-in descriptors in `src/widgets/catalog/*.rs` use `..WidgetCapabilities::NONE`, and only `PR_DESCRIPTOR` in `tests/widget_contract_and_mocks.rs` constructs `WidgetCapabilities` without a struct-update base.
- `src/widgets/catalog/mod.rs` already defines `sanitize_span_text` (filtering `!ch.is_ascii_control()`), `clean_non_empty`, and `push_icon_prefix` (which emits `OutputSpan::icon(icon)` followed by `OutputSpan::normal(" ")`), matching `RenderedSegment::plain_text()` in `src/widgets/contract.rs`.

## Goals / Non-Goals

**Goals:**
- Add `WidgetInstance.label: Option<String>` and `WidgetInstance::with_label` under `schemaVersion: 1` with lossless `None` omission and `Some("")` round-trip preservation.
- Add `WidgetCapabilities.supports_label: bool` (defaulting to `false` in `WidgetCapabilities::NONE`) and `Widget::default_label(&self, _instance: &WidgetInstance) -> &'static str { "" }`.
- Expose `resolve_widget_label` and `push_label_prefix` in `src/widgets/contract.rs` (re-exported via `src/widgets/mod.rs` and available to `src/widgets/catalog/`), enforcing `supports_label`, `effective_raw`, precedence (`instance.label` -> `options["label"]` -> `widget.default_label(instance)`), and ASCII control-character sanitization.
- Cover all behaviors with unit and integration tests without touching the 33 built-in catalog widget implementations yet (deferred to Phase 2).

**Non-Goals:**
- Migrating built-in widgets in `src/widgets/catalog/*.rs` or setting `supports_label: true` on the 27 data widgets (Phase 2).
- Adding TUI Property Inspector controls or fixing `commit_text_capture` (Phase 3).
- Modifying `SpanRole::Label` styling in `src/render/style.rs`.

## Decisions

### Decision 1: Place `resolve_widget_label` and `push_label_prefix` in `src/widgets/contract.rs` accepting `&dyn Widget`
- **Choice:** Define `pub fn resolve_widget_label(widget: &dyn Widget, instance: &WidgetInstance, globals: &GlobalConfig) -> Option<String>` and `pub fn push_label_prefix(widget: &dyn Widget, spans: &mut Vec<OutputSpan>, instance: &WidgetInstance, globals: &GlobalConfig)` in `src/widgets/contract.rs`, re-export both from `src/widgets/mod.rs`, and re-export `push_label_prefix` inside `src/widgets/catalog/mod.rs` for ergonomic catalog use in Phase 2.
- **Rationale:** Accepting `&dyn Widget` works seamlessly with both `&Self` inside `impl Widget for ConcreteWidget` (via unsized coercion) and `&dyn Widget` obtained from `WidgetRegistry::get(...)` or custom v2 widgets. Putting the helpers in `contract.rs` keeps a single authoritative implementation shared by built-in widgets, custom v2 widgets, and the TUI Inspector.
- **Alternatives Considered:**
  - *Keeping `push_label_prefix` private (`pub(crate)`) in `src/widgets/catalog/mod.rs`:* Prevents custom v2 widgets and integration tests from reusing the exact prefix emission contract.
  - *Generic `<W: Widget + ?Sized>` signature:* Equivalent at call sites for concrete widgets, while `&dyn Widget` avoids monomorphization bloat and directly accepts `WidgetRegistry::get(...)` trait objects without requiring `impl Widget for dyn Widget`.

### Decision 2: Gate `resolve_widget_label` on `capabilities.supports_label` and emit `OutputSpan::label` + `OutputSpan::normal(" ")`
- **Choice:**
  1. `resolve_widget_label` checks:
     - `if !widget.descriptor().capabilities.supports_label { return None; }`
     - `if effective_raw(instance, globals) { return None; }`
     - `if let Some(raw) = instance.label.as_deref() { return clean_label_text(raw); }`
     - `if let Some(raw) = instance.options.get("label").and_then(serde_json::Value::as_str) { return clean_label_text(raw); }`
     - `clean_label_text(widget.default_label(instance))`
  2. `clean_label_text(raw: &str) -> Option<String>` strips ASCII control characters (`!ch.is_ascii_control()`), trims whitespace, and returns `None` when empty.
  3. `push_label_prefix` appends `OutputSpan::label(label)` and `OutputSpan::normal(" ")` when `resolve_widget_label` returns `Some(label)`.
- **Rationale:**
  - Gating on `supports_label` guarantees content widgets (`tool_confirmation`, `link`) that store primary content in `options["label"]` can never accidentally resolve a decorative prefix label.
  - Stopping fallback whenever `instance.label` is `Some(...)` (or `options["label"]` is a JSON string, including `""`) preserves explicit empty-string hiding (`Some("")` hides the default label without enabling `raw`, and legacy `"options": { "label": "" }` remains backward-compatible), while ignoring non-string `options["label"]` values per tolerant option parsing.
  - Emitting `OutputSpan::label(label)` + `OutputSpan::normal(" ")` mirrors `push_icon_prefix` and `SessionClockWidget`, keeping trailing whitespace in `SpanRole::Normal` while rendering `"{label} "` in plain text.
- **Alternatives Considered:**
  - *Combining label and trailing space into one `OutputSpan::label(format!("{label} "))`:* Inconsistent with `push_icon_prefix` and couples whitespace to the `Label` span role.
  - *Falling back to `default_label` when `instance.label` is `Some("")` or whitespace-only:* Violates the explicit empty-string hiding requirement.

## Risks / Trade-offs

- **[Struct literal compilation breaks when adding fields to `WidgetInstance` and `WidgetCapabilities`]** → Update the two struct literals lacking `..` bases (`src/config/schema.rs` test fixture and `PR_DESCRIPTOR` in `tests/widget_contract_and_mocks.rs`) in this phase and verify the full workspace compiles cleanly.
- **[Built-in widgets still have `supports_label: false` until Phase 2]** → Expected by design; Phase 1 validates the contract through unit tests in `src/widgets/contract.rs` and custom widget integration tests in `tests/widget_contract_and_mocks.rs`, leaving all existing Phase 2 catalog tests untouched and passing.
