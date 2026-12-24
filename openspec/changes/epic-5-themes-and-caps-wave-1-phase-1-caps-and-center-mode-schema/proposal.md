# Proposal

## Why

Before rendering element caps, per-widget separator overrides, or viewport-midpoint center-mode mirroring, the `schemaVersion: 1` configuration and preset data models must represent those fields cleanly with full backward compatibility and orthogonal `ThemeKind` composition.

## What Changes

- Add `CenterMode` (`Off` default, `Literal`, `Mirror`; serialized as `"off"`, `"literal"`, `"mirror"` and also deserializing JSON booleans `false -> Off` and `true -> Literal`) to `src/config/schema.rs` and re-export from `src/config/mod.rs`.
- Add optional `start_cap`, `end_cap`, `start_cap_fg`, `end_cap_fg`, and `center_mode` fields to `GlobalConfig` (`src/config/schema.rs`) and `VisualGlobals` (`src/config/presets.rs`), with `ThemeKind::Layout` applying `start_cap`, `end_cap`, `center_mode` and `ThemeKind::Color` applying `start_cap_fg`, `end_cap_fg`.
- Add optional `start_cap`, `end_cap`, `separator`, `start_cap_fg`, and `end_cap_fg` fields (plus builder helpers) to `WidgetInstance` in `src/config/schema.rs`, omitting `None` during serialization and preserving explicit `Some("")` suppression verbatim.
- Add unit tests in `src/config/schema.rs`, `src/config/presets.rs`, and `src/config/transfer.rs` covering legacy v1 deserialization, `Some("")` suppression, JSON boolean `center_mode` compat, `export_portable`/`import_config`, and `ThemeKind` orthogonal composition.

## Capabilities

### New Capabilities

### Modified Capabilities
- `config-schema-and-defaults`: Additive optional cap, cap-color, widget-separator, and `CenterMode` fields on `GlobalConfig` and `WidgetInstance` under `schemaVersion: 1`.
- `theme-palettes-and-nerd-font`: Propagate cap geometry (`start_cap`, `end_cap`, `center_mode`) and cap color overrides (`start_cap_fg`, `end_cap_fg`) through `VisualGlobals` and `UserPresetFile`.

## Impact

- Parent wave: `openspec/changes/epic-5-themes-and-caps-wave-1-caps-and-center-mode/`
- Depends on: Wave 1 design (`D-001`, `D-005`)
- Consumed by: `epic-5-themes-and-caps-wave-1-phase-2-cap-styling-and-nerd-font-fallback`, `epic-5-themes-and-caps-wave-1-phase-3-layout-caps-separators-and-center-mode`, Wave 2, Wave 3
- Target files: `src/config/schema.rs`, `src/config/presets.rs`, `src/config/mod.rs`, `src/config/transfer.rs` (tests).
- Verification: `cargo test --lib config::`, `cargo clippy --all-targets -- -D warnings`.
