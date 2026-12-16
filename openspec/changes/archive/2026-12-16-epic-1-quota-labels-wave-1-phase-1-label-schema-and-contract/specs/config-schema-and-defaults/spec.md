# Spec Delta

## ADDED Requirements

### Requirement: WidgetInstance label serialization, builder, and v1 compatibility
`WidgetInstance` SHALL expose an optional `label` string field and a `with_label` builder helper under `schemaVersion: 1` that omits `"label"` during JSON serialization when `None`, serializes `"label": ""` verbatim when `Some("")`, preserves non-empty labels identically across save/load round-trips, and deserializes legacy configurations lacking `"label"` without error or mutation of `options["label"]` or `extra`.

#### Scenario: Round-tripping None, empty string, and custom WidgetInstance labels
- **WHEN** `WidgetInstance` values constructed with `label: None`, `.with_label("")`, and `.with_label("5h")` are serialized to JSON and deserialized back (including via atomic `save_config` / `load_config`)
- **THEN** `label: None` omits the `"label"` key, `label: Some("")` emits `"label": ""` and deserializes back to `Some("")`, and `label: Some("5h")` round-trips identically alongside `extra` fields under `schemaVersion: 1`

#### Scenario: Deserializing legacy schemaVersion 1 configs without top-level label
- **WHEN** a `schemaVersion: 1` JSON configuration omits top-level `"label"` while setting `"options": { "label": "elapsed" }`
- **THEN** deserialization succeeds with `WidgetInstance.label == None` and `options["label"] == "elapsed"` preserved verbatim
