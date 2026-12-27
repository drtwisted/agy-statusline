## MODIFIED Requirements

### Requirement: Theme-wide and per-widget cap and separator override schema
`GlobalConfig` and `VisualGlobals` SHALL support `start_cap`, `end_cap`, `start_cap_fg`, `end_cap_fg`, `center_mode` (`off`, `literal`, `mirror`, accepting booleans `false`/`true`), `capsule_fill` (`auto`, `on`, `off`), and `cap_join` (`standalone`, `chained`), and `WidgetInstance` SHALL support per-widget `start_cap`, `end_cap`, `separator`, `start_cap_fg`, and `end_cap_fg` overrides under `schemaVersion: 1`.

#### Scenario: Round-tripping omitted, suppressed, and custom cap and separator overrides
- **WHEN** a `schemaVersion: 1` config specifies global `start_cap`, `end_cap`, `center_mode: "literal"`, `capsule_fill: "on"`, `cap_join: "chained"`, and widgets with omitted, `""`, and custom `start_cap`/`end_cap`/`separator` values
- **THEN** serialization omits `None` and default keys (`center_mode: off`, `capsule_fill: auto`, `cap_join: standalone`), preserves explicit `""` suppression verbatim, deserializes legacy configs without these keys to defaults (`None` / `off` / `auto` / `standalone`), and accepts JSON `"center_mode": true` as `literal`
