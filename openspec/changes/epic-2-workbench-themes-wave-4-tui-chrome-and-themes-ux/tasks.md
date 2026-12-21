# Tasks

## 1. Wave 4 Phase Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 3 Phase handoff changes (`epic-2-workbench-themes-wave-4-phase-1-chrome-and-preview-dock`, `epic-2-workbench-themes-wave-4-phase-2-nerd-font-tui-and-settings`, and `epic-2-workbench-themes-wave-4-phase-3-themes-browser-and-e2e`) via `openspec new change` and verify all three appear in `openspec list` with `proposal` done and `isPlanningComplete: false`.

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Complete `epic-2-workbench-themes-wave-4-phase-1-chrome-and-preview-dock` (collapse top chrome to 1-row `[1]` navigation header, strip debug breakpoint suffixes from `[2]`/`[3]` borders, consolidate clickable `Mock: < Scenario >`, `[PREVIEW: ...]`, and adaptive `Title:` preview row into `[4] Live Preview`, and update layout/chrome/input/shell tests) and verify `cargo test --lib tui::layout` and `cargo test --test tui_shell_and_layout` pass.
- [ ] 2.2 Complete `epic-2-workbench-themes-wave-4-phase-2-nerd-font-tui-and-settings` (create centralized 1-cell BMP PUA `src/tui/icons.rs` (`TuiIcons::for_nerd_font`), wire Nerd Font / ASCII chrome across TUI modules, and add `Nerd Font` (`Auto | On | Off`) and `Theme BG` (`Transparent | Solid`) controls to `src/tui/settings.rs` and `src/tui/welcome.rs`) and verify `cargo test --lib tui::icons` and `cargo test --test tui_settings_window` pass.
- [ ] 2.3 Complete `epic-2-workbench-themes-wave-4-phase-3-themes-browser-and-e2e` (upgrade `[Themes]` with `All | Layout | Color | Compound` filter tabs via `f`/`F` + click, inline 5-dot palette swatches, live `Theme BG` toggle via `b` + click, rich `[3] Theme Details` swatches, updated Welcome starter Layout/Color controls, and full responsive/E2E verification across `160x45`..`36x10`) and verify `cargo test` and `cargo clippy --all-targets -- -D warnings` pass.

## Workflow follow-up

- Execute generated Tier 3 phase handoffs (`epic-2-workbench-themes-wave-4-phase-1-chrome-and-preview-dock`, `epic-2-workbench-themes-wave-4-phase-2-nerd-font-tui-and-settings`, `epic-2-workbench-themes-wave-4-phase-3-themes-browser-and-e2e`) sequentially via `apply-wave`.
- Once all three phases complete (`2.1` through `2.3` checked), validate `epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux` strictly, sync specs, archive `epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux`, and run `decisions.py sync --change epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux`.
