# Design

## Context

Phase 1 of `epic-5-themes-and-caps-wave-1-caps-and-center-mode` introduces the additive `schemaVersion: 1` config and preset fields required by Phases 2–3, Wave 2, and Wave 3. See parent `openspec/changes/epic-5-themes-and-caps-wave-1-caps-and-center-mode/design.md` for full architectural rationale.

## Goals / Non-Goals

**Goals:**
- Define `CenterMode` (`Off`, `Literal`, `Mirror`) with custom `Deserialize` accepting `"off"` / `"literal"` / `"mirror"` and JSON booleans `false -> Off` / `true -> Literal`.
- Add `start_cap`, `end_cap`, `start_cap_fg`, `end_cap_fg`, and `center_mode` to `GlobalConfig` and `VisualGlobals`.
- Add `start_cap`, `end_cap`, `separator`, `start_cap_fg`, and `end_cap_fg` (plus chainable builders) to `WidgetInstance`.
- Wire `VisualGlobals::apply_layout_to`, `apply_color_to`, `apply_to`, and `From<&GlobalConfig>` cleanly so orthogonal `ThemeKind::Layout` / `Color` / `Compound` preset composition preserves unrelated dimensions.

**Non-Goals:**
- Rendering caps, pill-blending colors, or applying `center_mode` in `src/render/` (Phases 2–3).
- TUI or CLI controls (Waves 2–3).

## Decisions

1. **`CenterMode` enum serialization & boolean compatibility:**
   - Serialize as `"off"`, `"literal"`, `"mirror"`.
   - Use `#[serde(default, skip_serializing_if = "CenterMode::is_off")]` on `GlobalConfig` and `VisualGlobals` so existing default configs and presets emit identical JSON when `center_mode` is `Off`!
   - Implement `Deserialize` via a serde `Visitor` accepting `visit_bool(false) => Off`, `visit_bool(true) => Literal`, and `visit_str` matching `"off"` / `"literal"` / `"mirror"` (case-insensitive or exact lowercase `snake_case`), rejecting invalid strings/types cleanly.
2. **Optional fields & `Some("")` preservation:**
   - All `Option<String>` and `Option<ColorSpec>` cap/separator fields use `#[serde(default, skip_serializing_if = "Option::is_none")]` so omitted JSON keys deserialize to `None` (inherit global) and explicit `""` serializes as `""` and deserializes to `Some("")` (suppress global).
3. **`VisualGlobals` layout vs color partition:**
   - `apply_layout_to`: updates `default_padding`, `default_separator`, `minimalist`, `start_cap`, `end_cap`, `center_mode`.
   - `apply_color_to`: updates `palette`, `fg`, `bg`, `inherit_colors`, `global_bold`, `start_cap_fg`, `end_cap_fg`.
   - `UserPresetFile` already deserializes `visual_globals` / `globals` as `VisualGlobals`, so user preset files automatically gain all new fields!
4. **Re-exports & rustdoc hygiene:**
   - Re-export `CenterMode` from `src/config/mod.rs` alongside `NerdFontMode` and `MergeMode`.
   - Document every new public type, variant, field, and builder cleanly with zero clippy warnings (`-D warnings`).

## Risks / Trade-offs

- **Existing struct literal updates in tests/presets → Mitigation:** `GlobalConfig`, `VisualGlobals`, and `WidgetInstance` literals using `..Default::default()` / `..WidgetInstance::new(...)` compile seamlessly; check all explicit full-field constructors in `src/` and `tests/` via `cargo test` and `cargo clippy --all-targets -- -D warnings`.
