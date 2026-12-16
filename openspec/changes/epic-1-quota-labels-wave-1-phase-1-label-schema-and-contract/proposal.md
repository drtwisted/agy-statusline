# Proposal

## Why

Wave 1 establishes a universal, backward-compatible display-label contract across `agy-statusline`. Before migrating the 33 built-in widgets or exposing label editing in the TUI Property Inspector, the core configuration schema (`WidgetInstance`) and widget contract (`Widget`, `WidgetCapabilities`, and shared resolution helpers) must define `label`, `supports_label`, `default_label`, and deterministic precedence/raw-mode rules.

## What Changes

- Add `pub label: Option<String>` (`#[serde(default, skip_serializing_if = "Option::is_none")]`) and a `with_label` builder method to `WidgetInstance` in `src/config/schema.rs`, ensuring `None` omits `"label"`, `Some("")` serializes `"label": ""` verbatim, and existing `schemaVersion: 1` configs deserialize without migration.
- Add `pub supports_label: bool` to `WidgetCapabilities` and `fn default_label(&self, _instance: &WidgetInstance) -> &'static str { "" }` to the `Widget` trait in `src/widgets/contract.rs`.
- Implement shared label resolution and span-prefix helpers (`resolve_widget_label` and `push_label_prefix`) in `src/widgets/contract.rs` / `src/widgets/catalog/mod.rs` enforcing precedence `instance.label -> instance.options["label"] -> widget.default_label(instance)`, ASCII control-character sanitization, explicit `Some("")` hiding, and suppression under `effective_raw(instance, globals) == true`.
- Update any `WidgetInstance` struct-literal test sites if needed and add unit/integration tests in `src/config/schema.rs`, `src/widgets/contract.rs`, `tests/config_persistence.rs`, and `tests/widget_contract_and_mocks.rs` verifying serde round-trips, precedence, sanitization, and raw-mode behavior.

## Capabilities

### New Capabilities
- None (delivers the schema and contract foundation of Wave 1's `widget-configurable-labels` capability).

### Modified Capabilities
- `config-schema-and-defaults`: Add optional `WidgetInstance.label` with `Some("")` round-trip preservation under `schemaVersion: 1`.
- `widget-system`: Add `WidgetCapabilities.supports_label`, `Widget::default_label`, and shared label resolution helpers.

## Impact

- **Parent wave:** `openspec/changes/epic-1-quota-labels-wave-1-widget-labels/` (Decisions D-001, D-005)
- **Depends on:** `epic-1-quota-labels-wave-1-widget-labels` (planning complete)
- **Consumed by:** `epic-1-quota-labels-wave-1-phase-2-catalog-label-migration`, `epic-1-quota-labels-wave-1-phase-3-inspector-label-and-empty-override`, and `epic-1-quota-labels-wave-2-quota-modes`
