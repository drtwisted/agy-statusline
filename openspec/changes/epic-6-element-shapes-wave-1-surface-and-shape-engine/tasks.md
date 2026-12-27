# Tasks

## 1. Wave 1 Phase Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 3 phase handoffs (`epic-6-element-shapes-wave-1-phase-1-surface-schema-and-palettes`, `epic-6-element-shapes-wave-1-phase-2-capsule-surface-and-cutout-caps`, and `epic-6-element-shapes-wave-1-phase-3-chained-powerline-and-center-mode`) via `openspec new change` and verify all three appear in `openspec list`.

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Execute `epic-6-element-shapes-wave-1-phase-1-surface-schema-and-palettes` (`CapsuleFillMode` `auto | on | off`, `CapJoinMode` `standalone | chained`, `ThemePalette.surface` & `ThemePalette.surface_alt` across all 16 built-in Color palettes with WCAG contrast checks, `VisualGlobals` `ThemeKind` propagation, and `.json` / `agyt1z:` share parity) and verify `cargo test --lib config::`, `cargo test --test config_schema --test config_presets_and_transfer`, and `cargo clippy --all-targets -- -D warnings`.
- [x] 2.2 Execute `epic-6-element-shapes-wave-1-phase-2-capsule-surface-and-cutout-caps` (solid-cap classification, capsule-mode element surface resolution and separator `bg` isolation preserving legacy `high-contrast`, automatic inward cutout cap inversion, and Nerd Font Off PUA-free degradation) and verify `cargo test --lib render::caps --lib render::style`, `cargo test --test render_width_color_style`, and `cargo clippy --all-targets -- -D warnings`.
- [ ] 2.3 Execute `epic-6-element-shapes-wave-1-phase-3-chained-powerline-and-center-mode` (layout-engine integration for capsule-mode fills, `CapJoinMode::Chained` alternating `surface` / `surface_alt` and solid/thin-divider boundaries, `MergeMode` outer capsules, `CenterMode` `literal`/`mirror` cutout & chained orientation, `edit_mode` isolation, `WidgetHitSpan` monotonicity, and Nerd Font Off parity) and verify `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate --specs --strict --report findings`.

## Workflow follow-up

- Execute generated Tier 3 phase handoffs (`epic-6-element-shapes-wave-1-phase-1..3-*`) sequentially via `apply-wave`.
- Once all Wave 1 phases complete (`2.1` through `2.3` checked), sync Wave 1 specs (`element-surface-and-shape-engine`, `theme-palettes-and-nerd-font`, `element-caps-and-center-mode`, `theme-export-import-sharing`), archive `epic-6-element-shapes-wave-1-surface-and-shape-engine`, and run `decisions.py sync --change epic-6-element-shapes-wave-1-surface-and-shape-engine`.
