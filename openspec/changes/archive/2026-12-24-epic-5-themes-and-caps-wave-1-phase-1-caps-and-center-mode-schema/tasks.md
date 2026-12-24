# Tasks

## 1. Schema Types and Builders

- [x] 1.1 Add `CenterMode` (`Off` default, `Literal`, `Mirror`; custom `Deserialize` accepting `"off"`/`"literal"`/`"mirror"` and JSON booleans `false`/`true`, plus `is_off()`), global `start_cap`, `end_cap`, `start_cap_fg`, `end_cap_fg`, and `center_mode` on `GlobalConfig`, and per-widget `start_cap`, `end_cap`, `separator`, `start_cap_fg`, `end_cap_fg` (with chainable builders) on `WidgetInstance` in `src/config/schema.rs`, re-exporting `CenterMode` in `src/config/mod.rs`. Verify `cargo test --lib config::schema`.

## 2. Preset VisualGlobals and ThemeKind Propagation

- [x] 2.1 Add `start_cap`, `end_cap`, `center_mode`, `start_cap_fg`, and `end_cap_fg` to `VisualGlobals` in `src/config/presets.rs`, updating `From<&GlobalConfig>`, `apply_layout_to` (caps + `center_mode`), `apply_color_to` (cap fg overrides), and `apply_to` without altering existing built-in preset defaults. Verify `cargo test --lib config::presets`.

## 3. Unit Tests and Verification

- [x] 3.1 Add unit tests in `src/config/schema.rs`, `src/config/presets.rs`, and `src/config/transfer.rs` covering legacy `schemaVersion: 1` deserialization, `None` omission vs `Some("")` suppression vs custom symbols, `CenterMode` string/bool serde & invalid value rejection, `export_portable` / `import_config` (Replace and Merge with `null` reset), and orthogonal `ThemeKind::Layout` / `Color` / `Compound` preset composition. Verify `cargo test --lib config::` passes.
- [x] 3.2 Run full workspace checks (`cargo test` and `cargo clippy --all-targets -- -D warnings`) and confirm zero regressions or warnings.
