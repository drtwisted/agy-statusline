# config-schema-and-defaults Specification

## Purpose

Defines the versioned `schemaVersion: 1` configuration data model, canonical v1 widget type identifiers, color/padding/formatting/hiding value encodings, lossless v2 extension preservation, and zero-config default layout for `agy-statusline`.

## Requirements

### Requirement: Versioned root configuration structure and JSON naming
The configuration schema SHALL serialize and deserialize a root configuration object with `"schemaVersion": 1`, `"lines"` (ordered list of line objects), `"title"` (plain-text window title strip configuration), and `"globals"` (global visual and formatting overrides), using `snake_case` keys for all nested fields and `"type"` for widget type identifiers.

#### Scenario: Round-tripping a complete v1 configuration
- **WHEN** a `Config` containing multiple lines, styled widgets, hide conditions, global overrides, and a title strip is serialized to JSON and deserialized back
- **THEN** the root JSON key is `"schemaVersion": 1`, nested keys use `snake_case`, and the deserialized `Config` equals the original

### Requirement: Canonical v1 widget type identifiers with forward-compatible unknown types
The configuration module SHALL expose canonical `snake_case` string constants for all v1 built-in widget types while allowing arbitrary unknown widget type strings (such as future v2 widgets) to deserialize and serialize without error.

#### Scenario: Deserializing an unknown future widget type
- **WHEN** a configuration JSON contains a widget with `"type": "custom_command"` and widget-specific `"options"`
- **THEN** deserialization succeeds and preserves both the widget type string and its `"options"` map verbatim

### Requirement: Color, padding, merge, number-format, and hide-rule value encodings
The schema SHALL support Basic 16 named colors, 256-color palette indices (`0..=255` or `"ansi256:<n>"`), and `#RRGGBB` truecolor hex strings; uniform integer or `{ "left", "right" }` padding specifications; merge modes (`off`, `merge`, `merge_no_padding`); number formatting modes (`precise`, `compact`, `whole` with optional decimal places); and conditional hide rules (`zero`, `no_vcs`, `no_data`, `empty`, `default_value`, `idle`, `merge_target_hidden`).

#### Scenario: Parsing valid color encodings and rejecting malformed colors
- **WHEN** a widget specifies `"fg": "bright_cyan"`, `"bg": "#1e1e2e"`, or `"fg": 196` (or `"ansi256:196"`)
- **THEN** each color deserializes to its corresponding Basic 16, Truecolor RGB, or Ansi256 representation, whereas an invalid hex string like `"#zzzzzz"` or unknown color name returns a deserialization error

#### Scenario: Parsing uniform and asymmetric padding specifications
- **WHEN** `globals.default_padding` is specified as `1` or as `{ "left": 2, "right": 0 }`
- **THEN** both forms deserialize cleanly into equivalent left/right padding values

### Requirement: Lossless preservation of unknown forward-compatible fields
Every extensible configuration object (root config, line config, title config, global config, and widget instance) SHALL capture unrecognized JSON keys in a deterministic key-ordered `extra` map so future v2 fields (such as `gradient`, `powerline`, or `custom_commands`) survive load-and-save round-trips without data loss.

#### Scenario: Preserving v2 extension fields across round-trip serialization
- **WHEN** a configuration JSON includes unknown keys at the root (`"powerline"`), line (`"gradient"`), title (`"custom_flag"`), globals (`"v2_theme"`), and widget (`"gradient_stops"`) levels
- **THEN** loading and re-serializing the configuration retains every unknown key and value at its exact nesting level

### Requirement: Zero-config default configuration layout
`Config::default()` SHALL return a valid `schemaVersion: 1` balanced single-line status bar configuration and paired plain-text window title strip using only canonical v1 widget identifiers and ASCII/standard-Unicode-safe separators with no Nerd Font glyphs required.

#### Scenario: Constructing and serializing zero-config defaults
- **WHEN** `Config::default()` is created without reading any file from disk
- **THEN** it sets `schema_version` to `1`, defines a non-empty default line with canonical v1 widgets and a flex spacer, defines a non-empty default `title` widget strip, and round-trips cleanly through JSON serialization

### Requirement: WidgetInstance label serialization, builder, and v1 compatibility
`WidgetInstance` SHALL expose an optional `label` string field and a `with_label` builder helper under `schemaVersion: 1` that omits `"label"` during JSON serialization when `None`, serializes `"label": ""` verbatim when `Some("")`, preserves non-empty labels identically across save/load round-trips, and deserializes legacy configurations lacking `"label"` without error or mutation of `options["label"]` or `extra`.

#### Scenario: Round-tripping None, empty string, and custom WidgetInstance labels
- **WHEN** `WidgetInstance` values constructed with `label: None`, `.with_label("")`, and `.with_label("5h")` are serialized to JSON and deserialized back (including via atomic `save_config` / `load_config`)
- **THEN** `label: None` omits the `"label"` key, `label: Some("")` emits `"label": ""` and deserializes back to `Some("")`, and `label: Some("5h")` round-trips identically alongside `extra` fields under `schemaVersion: 1`

#### Scenario: Deserializing legacy schemaVersion 1 configs without top-level label
- **WHEN** a `schemaVersion: 1` JSON configuration omits top-level `"label"` while setting `"options": { "label": "elapsed" }`
- **THEN** deserialization succeeds with `WidgetInstance.label == None` and `options["label"] == "elapsed"` preserved verbatim

### Requirement: Optional universal label field on WidgetInstance
`WidgetInstance` SHALL include an optional `label` string field (`Option<String>`) serialized under `"label"` whenever `Some`—including explicit empty strings (`Some("")`)—and omitted when `None`, while preserving `schemaVersion: 1` compatibility and lossless `extra` field round-tripping.

#### Scenario: Round-tripping omitted, empty, and non-empty WidgetInstance labels
- **WHEN** `WidgetInstance` values with `label: None`, `label: Some("")`, and `label: Some("5h")` are serialized to JSON and deserialized back
- **THEN** `None` omits `"label"`, `Some("")` serializes `"label": ""` and deserializes back to `Some("")`, and `Some("5h")` round-trips identically without affecting `schemaVersion: 1` or `extra`

### Requirement: ThemePalette, use_theme_bg, and NerdFontMode under schemaVersion 1
`GlobalConfig` SHALL support backward-compatible `nerd_font` (`auto` default, `on`, `off`), `use_theme_bg` (boolean defaulting to `false`), and optional `palette` (`ThemePalette` with optional `fg`, `bg`, `muted`, `separator`, `info`, `success`, `warning`, `critical`, `categories`, and `widgets` color maps) fields serialized in `snake_case` under `schemaVersion: 1` while preserving lossless `extra` field round-tripping and legacy config deserialization.

#### Scenario: Deserializing legacy schemaVersion 1 configs without palette or nerd_font fields
- **WHEN** an existing `schemaVersion: 1` JSON configuration omits `globals.palette`, `globals.use_theme_bg`, and `globals.nerd_font`
- **THEN** deserialization succeeds with `globals.palette == None`, `globals.use_theme_bg == false`, and `globals.nerd_font == NerdFontMode::Auto`, and `Config::default()` omits `"palette"` during serialization

#### Scenario: Round-tripping GlobalConfig with full ThemePalette, use_theme_bg, and nerd_font
- **WHEN** a `Config` containing a populated `ThemePalette` (base tokens, severity colors, category accents keyed by `WidgetCategory::id()`, and widget accents keyed by `widget_ids::*`), `use_theme_bg: true`, and `nerd_font: NerdFontMode::On` is serialized to JSON and deserialized back
- **THEN** `"schemaVersion"` remains `1`, all `ThemePalette` entries and `GlobalConfig` fields round-trip identically, and invalid `ColorSpec` values inside `palette` fail deserialization cleanly

#### Scenario: Exporting portable JSON preserves palette, use_theme_bg, and nerd_font
- **WHEN** `export_portable` serializes a `Config` with `globals.palette`, `globals.use_theme_bg: true`, `globals.nerd_font: NerdFontMode::On`, and `_local` metadata
- **THEN** the exported JSON strips `_local` while preserving `globals.palette`, `globals.use_theme_bg`, and `globals.nerd_font`, and `import_config` round-trips them cleanly

### Requirement: Global and per-widget cap, separator override, and center_mode fields under schemaVersion 1
`GlobalConfig` SHALL support optional `start_cap`, `end_cap`, `start_cap_fg`, `end_cap_fg`, and `center_mode` (`off` default, `literal`, `mirror`; also accepting JSON booleans `false` and `true`) serialized in `snake_case`, and `WidgetInstance` SHALL support optional `start_cap`, `end_cap`, `separator`, `start_cap_fg`, and `end_cap_fg` overrides preserving `Some("")` suppression and `schemaVersion: 1` backward compatibility.

#### Scenario: Legacy schemaVersion 1 configs deserialize with cap and center_mode defaults
- **WHEN** an existing `schemaVersion: 1` JSON configuration omits all cap, cap-color, widget-separator, and `center_mode` keys
- **THEN** deserialization succeeds with `center_mode == CenterMode::Off` and all cap/override fields `None`, and re-serialization omits unset optional keys without altering `schemaVersion: 1` or `extra`

#### Scenario: Round-tripping explicit caps, empty-string suppressions, and CenterMode variants
- **WHEN** a `Config` specifies global caps, `center_mode` (`off`, `literal`, or `mirror`), cap color overrides, and per-widget `Some("")` suppressions and custom symbols
- **THEN** JSON serialization, `export_portable`, and `import_config` preserve every field losslessly and accept `"center_mode": true` as `CenterMode::Literal`
