# Spec Delta

## ADDED Requirements

### Requirement: Optional universal label field on WidgetInstance
`WidgetInstance` SHALL include an optional `label` string field (`Option<String>`) serialized under `"label"` whenever `Some`—including explicit empty strings (`Some("")`)—and omitted when `None`, while preserving `schemaVersion: 1` compatibility and lossless `extra` field round-tripping.

#### Scenario: Round-tripping omitted, empty, and non-empty WidgetInstance labels
- **WHEN** `WidgetInstance` values with `label: None`, `label: Some("")`, and `label: Some("5h")` are serialized to JSON and deserialized back
- **THEN** `None` omits `"label"`, `Some("")` serializes `"label": ""` and deserializes back to `Some("")`, and `Some("5h")` round-trips identically without affecting `schemaVersion: 1` or `extra`
