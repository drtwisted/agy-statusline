# Proposal

## Why

The five built-in pilled presets (`pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, `center-pilled`) still stamp hardcoded `widget.bg` overrides via `with_pill_bg()`, preventing orthogonal `ThemeKind::Color` switching and leaving newly added widgets unstyled, while `powerline` and `kanagawa-powerline` still use legacy thin `\u{e0b1}` separators instead of Wave 1's alternating-surface chained Powerline transitions.

## What Changes

- **`src/config/presets.rs`**:
  - Delete `with_pill_bg()` and refactor `pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, and `center-pilled` to leave widget `bg: None` so they rely on Wave 1 `palette.surface` + `capsule_fill: auto` (with neutral `Ansi256(237)` fallback on unstyled `pilled`).
  - Upgrade `powerline` (`Layout`) and `kanagawa-powerline` (`Compound`) to `cap_join: CapJoinMode::Chained`, `end_cap: Some("\u{e0b0}")`, `default_padding: PaddingSpec::uniform(1)`, and `default_separator: None` (keeping legacy `nerd-font` on `\u{e0b1}` thin separators).
- **Tests & Golden Snapshots (`src/config/presets.rs`, `tests/config_presets_and_transfer.rs`, `tests/render_engine_integration.rs`, `tests/snapshots/`)**:
  - Verify none of the 5 pilled or 2 powerline presets stamp hardcoded per-widget `bg` overrides, and newly added widgets automatically inherit the capsule/Powerline surface.
  - Verify orthogonal `pilled` + `Color` and `powerline` + `Color` composition across all 16 Color palettes, multi-color-level downsampling (`Truecolor`, `Ansi256`, `Basic16`, `None`), Nerd Font Off PUA-free parity, `preview --preset <id>` across all 31 built-in presets, and update `powerline` / `kanagawa-powerline` golden snapshots cleanly while keeping legacy non-powerline snapshots unchanged.

## Capabilities

### New Capabilities
- None.

### Modified Capabilities
- `community-theme-catalog`: Refactor built-in pilled presets onto `palette.surface` + `capsule_fill: auto`, upgrade `powerline` / `kanagawa-powerline` to `cap_join: Chained`, and update golden snapshots.

## Impact

- **Parent Wave**: `openspec/changes/epic-6-element-shapes-wave-2-cap-presets-and-cli/`
- **Depends on**: `epic-6-element-shapes-wave-2-phase-1-cap-shape-recipe-catalog`
- **Downstream consumers**: `epic-6-element-shapes-wave-2-phase-3-cli-caps-subcommand`, Wave 3 TUI Themes browser
- **Verification**: `cargo test --lib config::presets`, `cargo test --test config_presets_and_transfer --test render_engine_integration`, `cargo clippy --all-targets -- -D warnings`
