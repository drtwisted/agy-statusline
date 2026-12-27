# Tasks

## 1. Surface-Backed Presets, Chained Powerline Upgrade, and Snapshots

- [x] 1.1 Delete `with_pill_bg()` from `src/config/presets.rs`, refactor `pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, and `center-pilled` to leave widget `bg: None` (relying on `palette.surface` + `capsule_fill: auto`), and upgrade `powerline` / `kanagawa-powerline` to `cap_join: CapJoinMode::Chained`, `end_cap: Some("\u{e0b0}")`, `default_padding: PaddingSpec::uniform(1)`, and `default_separator: None`, updating unit tests in `src/config/presets.rs` (`cargo test --lib config::presets`).
- [x] 1.2 Update preset and orthogonal composition tests in `tests/config_presets_and_transfer.rs` to assert zero hardcoded per-widget `bg` on all 5 pilled and 2 powerline presets, verify orthogonal `pilled` + `Color` and `powerline` + `Color` composition across palettes, and verify newly added widgets automatically inherit the active capsule/Powerline surface (`cargo test --test config_presets_and_transfer`).
- [x] 1.3 Update contrast, downsampling, and Nerd Font Off parity tests in `tests/render_width_color_style.rs` and `tests/cli_e2e.rs` to cover surface-backed pilled presets and chained `powerline` / `kanagawa-powerline` across `Truecolor`, `Ansi256`, `Basic16`, and `None` under `NerdFontMode::On` and `Off` (`cargo test --test render_width_color_style --test cli_e2e`).
- [x] 1.4 Update `powerline` and `kanagawa-powerline` golden snapshots (`tests/snapshots/preset_powerline_working_100.snap`, `tests/snapshots/preset_kanagawa-powerline_working_100*.snap`) and verify all golden snapshots in `tests/render_engine_integration.rs` pass while preserving all 6 legacy non-powerline snapshots and the 5 pilled snapshots (`cargo test --test render_engine_integration`).
- [x] 1.5 Run full workspace verification (`cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate --specs --strict --report findings`) and confirm zero errors or warnings.

## Workflow follow-up

- Run independent Step 2 verification and strict decision validation (`decisions.py validate --change epic-6-element-shapes-wave-2-phase-2-surface-presets-and-snapshots --strict`).
- Sync delta specs, archive `epic-6-element-shapes-wave-2-phase-2-surface-presets-and-snapshots`, sync decisions, and tick task `2.2` in `openspec/changes/epic-6-element-shapes-wave-2-cap-presets-and-cli/tasks.md`.
