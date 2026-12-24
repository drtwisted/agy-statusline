## ADDED Requirements

### Requirement: Global and per-widget cap, separator override, and center_mode fields under schemaVersion 1
`GlobalConfig` SHALL support optional `start_cap`, `end_cap`, `start_cap_fg`, `end_cap_fg`, and `center_mode` (`off` default, `literal`, `mirror`; also accepting JSON booleans `false` and `true`) serialized in `snake_case`, and `WidgetInstance` SHALL support optional `start_cap`, `end_cap`, `separator`, `start_cap_fg`, and `end_cap_fg` overrides preserving `Some("")` suppression and `schemaVersion: 1` backward compatibility.

#### Scenario: Legacy schemaVersion 1 configs deserialize with cap and center_mode defaults
- **WHEN** an existing `schemaVersion: 1` JSON configuration omits all cap, cap-color, widget-separator, and `center_mode` keys
- **THEN** deserialization succeeds with `center_mode == CenterMode::Off` and all cap/override fields `None`, and re-serialization omits unset optional keys without altering `schemaVersion: 1` or `extra`

#### Scenario: Round-tripping explicit caps, empty-string suppressions, and CenterMode variants
- **WHEN** a `Config` specifies global caps, `center_mode` (`off`, `literal`, or `mirror`), cap color overrides, and per-widget `Some("")` suppressions and custom symbols
- **THEN** JSON serialization, `export_portable`, and `import_config` preserve every field losslessly and accept `"center_mode": true` as `CenterMode::Literal`
