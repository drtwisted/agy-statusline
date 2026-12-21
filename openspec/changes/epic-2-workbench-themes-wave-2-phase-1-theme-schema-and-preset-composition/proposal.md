# Proposal

## Why

Before rendering semantic per-widget palettes or shipping community color themes, `GlobalConfig` and `Preset` need backward-compatible `schemaVersion: 1` data types (`ThemePalette`, `use_theme_bg`, `NerdFontMode`, `ThemeKind`) and orthogonal, kind-aware `apply_preset` composition so `Layout` and `Color` themes can be combined without overwriting each other.

## What Changes

- Extend `src/config/schema.rs` (and re-exports in `src/config/mod.rs`) under `schemaVersion: 1`:
  - Add `NerdFontMode` (`auto` default, `on`, `off`), `ThemePalette` (`fg`, `bg`, `muted`, `separator`, `info`, `success`, `warning`, `critical`, `categories: BTreeMap<String, ColorSpec>`, `widgets: BTreeMap<String, ColorSpec>`), and `use_theme_bg: bool` (default `false`) to `GlobalConfig` with `#[serde(default)]` and `skip_serializing_if` so legacy configs round-trip cleanly and `export_portable` preserves them.
- Extend `src/config/presets.rs`:
  - Add `ThemeKind` (`layout`, `color`, `compound`), `Preset.kind`, `VisualGlobals.palette`, `VisualGlobals::apply_layout_to` / `apply_color_to` / `apply_to`, and `PresetCatalog::by_kind(ThemeKind)`.
  - Classify the 6 existing built-in presets (`default`, `minimal`, `compact`, `detailed` as `Layout`; `high-contrast`, `nerd-font` as `Compound`) while preserving existing IDs and ordering.
  - Make default `apply_preset` (`PresetApplyScope::LayoutAndVisual`) kind-aware: `Layout` updates `lines` (+ optional `title`) and structural globals while preserving active palette/colors; `Color` updates `palette` + color globals while preserving `lines`/`title` and structural globals (emitting no `TitlePreserved` notice when `title` is `None`); `Compound` updates both. Preserve `use_theme_bg`, `nerd_font`, `color_level`, and `number_format` unless `FullReset`.
  - Update `UserPresetFile` so omitted `"kind"` defaults to `ThemeKind::Compound`, `"kind": "color"` presets may omit `"lines"`, and `"palette"` is accepted at top-level or inside `visual_globals`/`globals`.
- Add and update unit/integration tests in `src/config/schema.rs`, `src/config/presets.rs`, `tests/config_schema_and_defaults.rs`, `tests/config_persistence_and_migrations.rs`, and `tests/config_presets_and_transfer.rs`.

## Capabilities

### New Capabilities
- *(none — implements Wave 2's config and preset contract)*

### Modified Capabilities
- `config-schema-and-defaults`: Add `ThemePalette`, `use_theme_bg`, and `NerdFontMode` on `GlobalConfig` under `schemaVersion: 1`.
- `config-presets-and-import-export`: Add `ThemeKind` discriminator, `PresetCatalog::by_kind`, color-only user preset loading, and kind-aware orthogonal `apply_preset`.

## Impact

- **Parent Wave:** `openspec/changes/epic-2-workbench-themes-wave-2-nerd-font-and-palettes/`
- **Depends on:** Archived Wave 1 (`epic-2-workbench-themes-wave-1-quota-and-models`).
- **Consumed by:** `epic-2-workbench-themes-wave-2-phase-2-palette-style-cascade`, `epic-2-workbench-themes-wave-2-phase-3-nerd-font-detection-and-widget-icons`, Wave 3 color catalog, and Wave 4 TUI `[Themes]` browser.
