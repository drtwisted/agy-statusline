# Tasks

## 1. Wave 2 Phase Handoff Scaffolding

- [x] 1.1 Scaffold all three proposal-only Tier 3 phase handoff changes (`epic-2-workbench-themes-wave-2-phase-1-theme-schema-and-preset-composition`, `epic-2-workbench-themes-wave-2-phase-2-palette-style-cascade`, and `epic-2-workbench-themes-wave-2-phase-3-nerd-font-detection-and-widget-icons`) via `openspec new change` and verify all three appear with `proposal` done and `isPlanningComplete: false` in `openspec list --json` and `openspec status --change <phase> --json`.

## 2. Phase Planning and Execution Tracking

- [ ] 2.1 Complete `epic-2-workbench-themes-wave-2-phase-1-theme-schema-and-preset-composition` (`ThemePalette`, `NerdFontMode`, and `use_theme_bg` on `GlobalConfig` under `schemaVersion: 1`; `ThemeKind` on `Preset` and `PresetCatalog::by_kind`; layout/color partitioning in `VisualGlobals` and kind-aware `apply_preset`; legacy-compatible and color-only `UserPresetFile` loading) and verify `cargo test --lib config:: && cargo test --test config_schema_and_defaults --test config_persistence_and_migrations --test config_presets_and_transfer` passes.
- [ ] 2.2 Complete `epic-2-workbench-themes-wave-2-phase-2-palette-style-cascade` (`SpanStyleContext`, `resolve_span_style_with_context`, `resolve_widget_base_style_with_context`, `resolve_separator_style` palette/severity/role/`use_theme_bg` cascade in `src/render/style.rs`, and `src/render/layout.rs` registry-category and segment-severity wiring) and verify `cargo test --lib render:: && cargo test --test render_width_color_style --test render_multiline_layout --test render_engine_integration` passes.
- [ ] 2.3 Complete `epic-2-workbench-themes-wave-2-phase-3-nerd-font-detection-and-widget-icons` (`src/render/nerd_font.rs` cached bounded OS font-dir scan + `AGY_STATUSLINE_NERD_FONT`, `RenderOptions`/`CliEnv` deterministic Nerd Font injection, `RenderEvalOptions.nerd_font`, `Widget::default_nerd_icon` BMP PUA icons across all 33 built-in widgets, `options.icon = ""` explicit suppression, `AgentStateWidget` ASCII indicator dedup, `render_title` safeguard, and enriched `ICON_OPTION` presets) and verify `cargo test` passes with zero regressions across all unit, integration, and golden snapshot tests.

## Workflow follow-up

- Execute Phases `1` through `3` sequentially via `apply-wave`.
- Once all three phases are archived and tasks `2.1` through `2.3` are checked, validate `epic-2-workbench-themes-wave-2-nerd-font-and-palettes` strictly, sync its delta specs into `openspec/specs/`, sync its decisions via `decisions.py sync --change epic-2-workbench-themes-wave-2-nerd-font-and-palettes`, and archive `epic-2-workbench-themes-wave-2-nerd-font-and-palettes`.
