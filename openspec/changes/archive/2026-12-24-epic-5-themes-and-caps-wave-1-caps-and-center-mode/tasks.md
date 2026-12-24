# Tasks

## 1. Wave 1 Phase Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 3 Phase handoffs (`epic-5-themes-and-caps-wave-1-phase-1-caps-and-center-mode-schema`, `epic-5-themes-and-caps-wave-1-phase-2-cap-styling-and-nerd-font-fallback`, and `epic-5-themes-and-caps-wave-1-phase-3-layout-caps-separators-and-center-mode`) via `openspec new change` and verify all three appear in `openspec list`.

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Complete `epic-5-themes-and-caps-wave-1-phase-1-caps-and-center-mode-schema` (`CenterMode`, `GlobalConfig`/`VisualGlobals`/`WidgetInstance` cap/separator/cap-color fields, `ThemeKind` apply rules, serde & legacy v1 compat tests) via `apply-wave` and verify `cargo test --lib config::` and `cargo clippy --all-targets -- -D warnings`.
- [x] 2.2 Complete `epic-5-themes-and-caps-wave-1-phase-2-cap-styling-and-nerd-font-fallback` (`src/render/caps.rs` pure cap color auto pill-blending + explicit overrides, directional glyph reflection table, and Nerd Font Off PUA degradation helper + unit tests) via `apply-wave` and verify `cargo test --lib render::` and `cargo clippy --all-targets -- -D warnings`.
- [x] 2.3 Complete `epic-5-themes-and-caps-wave-1-phase-3-layout-caps-separators-and-center-mode` (outer-capsule merged-group cap emission, trailing widget separator override in `StandardSeparatorRenderer`, viewport-midpoint `CenterMode::Literal`/`Mirror` layout + unbounded fallback, Stage 2/3 overflow & `WidgetHitSpan` coverage, and render/CLI preview integration tests) via `apply-wave` and verify `cargo test` and `cargo clippy --all-targets -- -D warnings`.

## Workflow follow-up

- Execute Phases `2.1` through `2.3` sequentially using `apply-wave`.
- Once all three phases are archived and checked off, validate `epic-5-themes-and-caps-wave-1-caps-and-center-mode --strict`, sync specs (`element-caps-and-center-mode`, `config-schema-and-defaults`, `theme-palettes-and-nerd-font`, `render-multiline-layout-and-spans`), archive Wave 1, and run `decisions.py sync --change epic-5-themes-and-caps-wave-1-caps-and-center-mode`.
