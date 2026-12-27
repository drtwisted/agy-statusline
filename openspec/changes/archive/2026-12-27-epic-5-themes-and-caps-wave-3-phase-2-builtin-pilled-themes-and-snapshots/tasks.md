# Tasks

## 1. Built-In Pilled Layout and Compound Presets

- [x] 1.1 Implement `builtin_pilled`, `builtin_catppuccin_pilled`, `builtin_tokyo_night_pilled`, `builtin_kanagawa_pilled`, and `builtin_center_pilled` in `src/config/presets.rs` (expanding `builtin_presets()` from 26 to 31 in deterministic `Layout -> Color -> Compound` order with elevated surface pill backgrounds, Wave 1 cap/separator/`center_mode` primitives, and zero hardcoded `options.icon`), and update catalog count/ID assertions across `src/config/presets.rs`, `tests/config_presets_and_transfer.rs`, and any TUI preset count tests; verify with `cargo test --lib config::presets` and `cargo test --test config_presets_and_transfer`.

## 2. Contrast, Downsampling, Nerd Font Off Parity, CLI Preview, and Golden Snapshots

- [x] 2.1 Add WCAG contrast tests (primary fg `>= 4.5:1`, semantic widget/severity accents `>= 3.0:1` against elevated pill `bg`), multi-color-level downsampling non-collapse tests (`Truecolor`, `Ansi256`, `Basic16`, `None` across `use_theme_bg: false/true`), and Nerd Font On vs Off zero-PUA (`U+E000..=U+F8FF`) + `center-pilled` mirroring assertions in `tests/render_width_color_style.rs` and `src/config/presets.rs`; verify with `cargo test --test render_width_color_style`.
- [x] 2.2 Add curated golden snapshots for `pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, and `center-pilled` (including Nerd Font Off parity and `center-pilled` mirrored caps) in `tests/render_engine_integration.rs` + `tests/snapshots/`, and expand `tests/cli_e2e.rs` to verify `agy-statusline preview --preset <id>` across all 31 built-in presets; verify full `cargo test` and `cargo clippy --all-targets -- -D warnings` pass cleanly.
