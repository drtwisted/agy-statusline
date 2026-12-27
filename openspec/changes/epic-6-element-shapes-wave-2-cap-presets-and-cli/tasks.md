# Tasks

## 1. Wave 2 Phase Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 3 phase handoffs (`epic-6-element-shapes-wave-2-phase-1-cap-shape-recipe-catalog`, `epic-6-element-shapes-wave-2-phase-2-surface-presets-and-snapshots`, and `epic-6-element-shapes-wave-2-phase-3-cli-caps-subcommand`) via `openspec new change` and verify all three appear in `openspec list`.

## 2. Phase Planning and Execution Tracking

- [ ] 2.1 Execute `epic-6-element-shapes-wave-2-phase-1-cap-shape-recipe-catalog` (`src/config/cap_shapes.rs` 17-entry 4-group recipe catalog, `apply_cap_shape` / `detect_cap_shape`, spacing defaults & `keep_spacing`, and PUA-free NF-off previews) and verify `cargo test --lib config::cap_shapes` and `cargo clippy --all-targets -- -D warnings`.
- [ ] 2.2 Execute `epic-6-element-shapes-wave-2-phase-2-surface-presets-and-snapshots` (remove `with_pill_bg()` from all 5 pilled presets, upgrade `powerline` & `kanagawa-powerline` to `cap_join: Chained`, verify orthogonal Color × Layout composition, multi-color-level downsampling, Nerd Font Off PUA-free parity, and update golden snapshots) and verify `cargo test --lib config::presets`, `cargo test --test config_presets_and_transfer --test render_engine_integration`, and `cargo clippy --all-targets -- -D warnings`.
- [ ] 2.3 Execute `epic-6-element-shapes-wave-2-phase-3-cli-caps-subcommand` (`src/cli/caps_cmd.rs` and `Command::Caps` wiring in `src/cli/mod.rs` for `caps list | show | apply | set | clear`, `--json`, read-only `show`, corrupt-config guards, `_local` preservation, exit-code-`2` non-TTY routing, and E2E tests) and verify `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate --specs --strict --report findings`.

## Workflow follow-up

- Execute generated Tier 3 phase handoffs (`epic-6-element-shapes-wave-2-phase-1..3-*`) sequentially via `apply-wave`.
- Once all Wave 2 phases complete (`2.1` through `2.3` checked), validate `epic-6-element-shapes-wave-2-cap-presets-and-cli --strict`, sync Wave 2 specs (`cap-shape-recipes-and-cli`, `community-theme-catalog`, `cli-host-and-config-subcommands`), archive `epic-6-element-shapes-wave-2-cap-presets-and-cli`, and run `decisions.py sync --change epic-6-element-shapes-wave-2-cap-presets-and-cli`.
