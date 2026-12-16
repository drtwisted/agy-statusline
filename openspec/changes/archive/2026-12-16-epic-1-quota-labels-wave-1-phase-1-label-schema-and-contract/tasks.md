# Tasks

## 1. Configuration Schema (`WidgetInstance.label`)

- [x] 1.1 Add `pub label: Option<String>` (`#[serde(default, skip_serializing_if = "Option::is_none")]`) and `pub fn with_label(mut self, label: impl Into<String>) -> Self` to `WidgetInstance` in `src/config/schema.rs`, update the struct-literal fixture in `full_v1_config_round_trip_and_json_naming`, and add unit and persistence tests in `src/config/schema.rs` and `tests/config_persistence.rs` covering `None` omission, `Some("")` verbatim JSON round-trip, non-empty label + `extra` preservation, and legacy `schemaVersion: 1` deserialization with `options["label"]` intact; verify with `cargo test --lib config::schema` and `cargo test --test config_persistence`.

## 2. Widget Contract & Shared Label Helpers

- [x] 2.1 Add `pub supports_label: bool` to `WidgetCapabilities` (set to `false` in `WidgetCapabilities::NONE`) and `fn default_label(&self, _instance: &WidgetInstance) -> &'static str { "" }` to the `Widget` trait in `src/widgets/contract.rs`, and update `PR_DESCRIPTOR` in `tests/widget_contract_and_mocks.rs`; verify with `cargo test --lib widgets::contract` and `cargo test --test widget_contract_and_mocks`.
- [x] 2.2 Implement `pub fn resolve_widget_label` and `pub fn push_label_prefix` in `src/widgets/contract.rs` (re-exporting both in `src/widgets/mod.rs` and `push_label_prefix` in `src/widgets/catalog/mod.rs`) enforcing `supports_label` gating, `effective_raw` suppression, `instance.label -> options["label"] -> widget.default_label(instance)` precedence, explicit empty/blank suppression, and ASCII control-character sanitization; add unit tests in `src/widgets/contract.rs` and custom v2 dynamic-default integration tests in `tests/widget_contract_and_mocks.rs`; verify with `cargo test --lib widgets::contract` and `cargo test --test widget_contract_and_mocks`.

## 3. Phase Verification

- [x] 3.1 Run `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test --lib config::schema widgets::contract`, `cargo test --test config_persistence --test widget_contract_and_mocks`, full `cargo test`, `openspec validate epic-1-quota-labels-wave-1-phase-1-label-schema-and-contract --strict`, and `decisions.py validate --change epic-1-quota-labels-wave-1-phase-1-label-schema-and-contract --strict`, confirming all pass cleanly.
