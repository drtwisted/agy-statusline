# Tasks

## 1. Wave 3 Phase Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 3 Phase handoff changes (`epic-5-themes-and-caps-wave-3-phase-1-theme-share-codec-and-cli`, `epic-5-themes-and-caps-wave-3-phase-2-builtin-pilled-themes-and-snapshots`, and `epic-5-themes-and-caps-wave-3-phase-3-tui-theme-export-import-modals`) via `openspec new change` and verify all three appear in `openspec list`.

## 2. Phase Planning and Execution Tracking

- [ ] 2.1 Plan and implement `epic-5-themes-and-caps-wave-3-phase-1-theme-share-codec-and-cli` (add pure-Rust `miniz_oxide` dependency, implement `src/config/theme_share.rs` `.json` + `agyt1z:` deflate/base64url codec with 64 KiB/256 KiB limits, ID validation, `inspect_import_safety`, and atomic `<config-dir>/presets/<id>.json` persistence, and wire `agy-statusline theme export|import` in `src/cli/theme_cmd.rs` + `src/cli/mod.rs`); verify with `cargo test`, `cargo clippy --all-targets -- -D warnings`, and strict OpenSpec/decision validation.
- [ ] 2.2 Plan and implement `epic-5-themes-and-caps-wave-3-phase-2-builtin-pilled-themes-and-snapshots` (add the 5 curated built-in pilled presets `pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, and `center-pilled` to `src/config/presets.rs`, expanding `builtin_presets()` to 31, and lock WCAG contrast, multi-color-level downsampling, Nerd Font Off zero-PUA parity, CLI `preview --preset` checks, and golden snapshots); verify with `cargo test`, `cargo clippy --all-targets -- -D warnings`, and strict OpenSpec/decision validation.
- [ ] 2.3 Plan and implement `epic-5-themes-and-caps-wave-3-phase-3-tui-theme-export-import-modals` (Depends on: `epic-5-themes-and-caps-wave-3-phase-1-theme-share-codec-and-cli`, `epic-5-themes-and-caps-wave-3-phase-2-builtin-pilled-themes-and-snapshots`; add Option A rounded `Export (y)` / `Import (p)` buttons to `Themes`, Theme Export modal with best-effort OSC 52 copy + visible `agyt1z:` preview + `.json` file save, Theme Import modal with auto-detection + editable ID + collision/safety confirmation + `( Save to Themes )` / `( Save & Apply )` + immediate catalog reload, and headless `TestBackend` matrix `160x45`..`40x12` under Nerd Font On and Off); verify with `cargo test`, `cargo clippy --all-targets -- -D warnings`, and strict OpenSpec/decision validation.

## Workflow follow-up

- Execute each Tier 3 Phase handoff (`2.1` through `2.3`) via `apply-wave`.
- Once all three phases are checked `[x]`, validate `epic-5-themes-and-caps-wave-3-theme-sharing-and-pills` strictly, sync all delta specs (`theme-export-import-sharing`, `community-theme-catalog`, `tui-decluttered-chrome-and-theme-browser`, `cli-host-and-config-subcommands`), archive the wave, and run `decisions.py sync --change epic-5-themes-and-caps-wave-3-theme-sharing-and-pills`.
