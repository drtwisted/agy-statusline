# Tasks

## 1. GlobalConfig Schema Extensions (`src/config/schema.rs`)

- [x] 1.1 Add `NerdFontMode` (`auto` default, `on`, `off`), `ThemePalette` (`fg`, `bg`, `muted`, `separator`, `info`, `success`, `warning`, `critical`, `categories`, `widgets`, plus `is_empty`), and `GlobalConfig` fields `nerd_font`, `use_theme_bg`, and `palette` (`skip_serializing_if = "Option::is_none"`) under `schemaVersion: 1`, add unit and integration tests in `src/config/schema.rs`, `tests/config_schema.rs`, and `tests/config_persistence.rs` covering defaults, legacy deserialization, full round-trip, invalid `ColorSpec` rejection inside `palette`, and atomic save/load, and verify `cargo test --lib config::schema && cargo test --test config_schema --test config_persistence` passes.

## 2. ThemeKind, VisualGlobals Partitioning & Kind-Aware Preset Composition (`src/config/presets.rs`)

- [x] 2.1 Add `ThemeKind` (`layout`, `color`, `compound` default), `Preset.kind`, `VisualGlobals.palette`, partitioned `VisualGlobals::apply_layout_to` / `apply_color_to` / `apply_to`, and `PresetCatalog::by_kind(ThemeKind)`, classify the 6 built-in presets (`default`, `minimal`, `compact`, `detailed` as `Layout`; `high-contrast`, `nerd-font` as `Compound`), and implement kind-aware `apply_preset` across `LayoutAndVisual`, `VisualOnly`, and `FullReset` preserving `use_theme_bg`, `nerd_font`, `color_level`, `number_format`, and `extra` (unless `FullReset`) and omitting `TitlePreserved` notices when `title` is `None`; verify `cargo test --lib config::presets` passes.
- [x] 2.2 Update `UserPresetFile` loading in `src/config/presets.rs` so omitted `"kind"` defaults to `ThemeKind::Compound`, `"kind": "color"` presets may omit `"lines"` (while non-color presets omitting `"lines"` report a non-fatal diagnostic), and `"palette"` is accepted at top-level or inside `visual_globals`/`globals`, add unit and integration tests in `src/config/presets.rs` and `tests/config_presets_and_transfer.rs` covering `by_kind`, orthogonal `Color` + `Layout` composition, color-only and legacy user preset files, and `export_portable`/`import_config` round-tripping with `palette`/`use_theme_bg`/`nerd_font`, and verify `cargo test --lib config:: && cargo test --test config_presets_and_transfer` passes.

## 3. End-to-End Workspace Verification

- [x] 3.1 Run `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, `openspec validate epic-2-workbench-themes-wave-2-phase-1-theme-schema-and-preset-composition --strict`, and `decisions.py validate --change epic-2-workbench-themes-wave-2-phase-1-theme-schema-and-preset-composition --strict` and confirm all pass with zero warnings or regressions.
