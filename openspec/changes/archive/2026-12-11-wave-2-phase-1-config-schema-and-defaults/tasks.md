# Tasks

## 1. Value Encodings and Canonical Widget IDs

- [x] 1.1 Create `src/config/schema.rs` and wire `pub mod schema; pub use schema::*;` in `src/config/mod.rs` with `CURRENT_SCHEMA_VERSION = 1`, `pub mod widget_ids` canonical v1 widget type constants, and value types (`BasicColor`, `ColorSpec`, `ColorLevel`, `MergeMode`, `PaddingSpec`, `NumberFormatMode`, `NumberFormatConfig`, `HideCondition`) including custom serde codecs and unit tests verifying valid/invalid color and padding encodings pass `cargo test config::schema`

## 2. Core Configuration Structs and Zero-Config Defaults

- [x] 2.1 Implement `Config`, `LineConfig`, `TitleConfig`, `GlobalConfig`, and `WidgetInstance` in `src/config/schema.rs` with `#[serde(rename = "schemaVersion")]` at root, `snake_case` nested fields, `"type"` widget field, free-form `options`, and lossless `#[serde(flatten)] extra: BTreeMap<String, Value>` maps at every nesting level; verify with unit tests covering full round-trips, empty/partial JSON defaults, unknown widget types, and v2 extra field preservation via `cargo test config::schema`
- [x] 2.2 Implement `Config::default()` (balanced ASCII/standard-Unicode-safe 1-line layout + paired plain-text `title` strip + default `globals`) and add integration/unit tests verifying zero-config defaults use only canonical `widget_ids` and round-trip cleanly via `cargo test --all-targets`

## 3. Quality and OpenSpec Verification

- [x] 3.1 Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `openspec validate wave-2-phase-1-config-schema-and-defaults --strict` and confirm zero errors or warnings
