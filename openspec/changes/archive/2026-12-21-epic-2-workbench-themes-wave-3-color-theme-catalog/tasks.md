# Tasks

## 1. Wave 3 Phase Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 3 Phase handoff changes (`epic-2-workbench-themes-wave-3-phase-1-color-theme-palettes`, `epic-2-workbench-themes-wave-3-phase-2-layouts-compounds-and-catalog`, and `epic-2-workbench-themes-wave-3-phase-3-downsampling-cli-and-snapshots`) via `openspec new change` and verify all three appear in `openspec list` with `proposal` done and `isPlanningComplete: false`.

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Complete `epic-2-workbench-themes-wave-3-phase-1-color-theme-palettes` (author 16 canonical Linux/dev `ThemeKind::Color` palettes led by Kanagawa Wave/Dragon/Lotus in `src/config/palettes.rs` with base/severity/8-category/12-widget tokens and authentic `palette.bg`, plus contrast/completeness unit tests) and verify `cargo test --lib config::palettes` and `cargo clippy --all-targets -- -D warnings` pass.
- [x] 2.2 Complete `epic-2-workbench-themes-wave-3-phase-2-layouts-compounds-and-catalog` (add `powerline` `Layout` preset, reclassify legacy `nerd-font` as `Layout`, add 3 curated `Compound` showcases `kanagawa-powerline`, `tokyo-night-detailed`, and `catppuccin-compact` alongside `high-contrast`, assemble all 26 presets in deterministic `Layout -> Color -> Compound` order in `src/config/presets.rs`, and update catalog/render/widget/TUI caller tests) and verify `cargo test` passes.
- [x] 2.3 Complete `epic-2-workbench-themes-wave-3-phase-3-downsampling-cli-and-snapshots` (verify multi-color-level `Truecolor` / `Ansi256` / `Basic16` / `None` downsampling legibility across all 16 `Color` and 4 `Compound` themes with `use_theme_bg: false` and `true`, add CLI `preview --preset` E2E coverage across all 3 theme kinds, and add curated dark/light/powerline/compound golden snapshots) and verify `cargo test` and `cargo clippy --all-targets -- -D warnings` pass.

## Workflow follow-up

- Execute generated Tier 3 phase handoffs (`epic-2-workbench-themes-wave-3-phase-1-color-theme-palettes`, `epic-2-workbench-themes-wave-3-phase-2-layouts-compounds-and-catalog`, `epic-2-workbench-themes-wave-3-phase-3-downsampling-cli-and-snapshots`) sequentially via `apply-wave`.
- Once all three phases complete (`2.1` through `2.3` checked), validate `epic-2-workbench-themes-wave-3-color-theme-catalog` strictly, sync `community-theme-catalog` and `config-presets-and-import-export` specs, archive `epic-2-workbench-themes-wave-3-color-theme-catalog`, and run `decisions.py sync --change epic-2-workbench-themes-wave-3-color-theme-catalog`.
