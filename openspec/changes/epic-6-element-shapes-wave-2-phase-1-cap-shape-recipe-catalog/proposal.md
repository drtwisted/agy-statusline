# Proposal

## Why

Both the Wave 2 `agy-statusline caps` CLI subcommand and Wave 3's TUI Settings Cap Style selector need a single, pure, zero-allocation catalog of curated Cap Shape recipes covering Standalone Solids, Single-Symbol Cutouts, Chained Powerline Strips, Outline Wraps, and Reset (`none`), complete with shape-appropriate spacing defaults, active-shape detection, and PUA-free Nerd Font Off preview text.

## What Changes

- **`src/config/cap_shapes.rs` & `src/config/mod.rs`**:
  - Define `CapShapeCategory` (`StandaloneSolid`, `SingleCutout`, `ChainedPowerline`, `Outline`, `None`) and `CapShapeRecipe` with static metadata (`id`, `name`, `description`, `category`, `start_cap`, `end_cap`, `capsule_fill`, `cap_join`, `default_padding`, `default_separator`, `nf_off_preview`).
  - Expose `builtin_cap_shapes()` returning all 17 curated recipes in deterministic order (`pill`, `arrow`, `slant-lower`, `slant-upper`, `trapezoid`, `flame`, `half-block`, `ribbon`, `parallelogram-right`, `parallelogram-left`, `powerline`, `powerline-round`, `powerline-slant`, `parens`, `brackets`, `chevrons`, `none`).
  - Expose `find_cap_shape(id)`, `apply_cap_shape(&mut GlobalConfig, &CapShapeRecipe, keep_spacing: bool)`, and `detect_cap_shape(&GlobalConfig) -> Option<&'static CapShapeRecipe>`.
  - Add thorough unit tests in `src/config/cap_shapes.rs` verifying catalog completeness, unique IDs, spacing defaults vs `keep_spacing: true`, color/palette/terminal-preference preservation, `apply_cap_shape` -> `detect_cap_shape` round-tripping, and zero BMP PUA codepoints in `nf_off_preview`.

## Capabilities

### New Capabilities
- None (implements the pure recipe catalog subset of `cap-shape-recipes-and-cli`).

### Modified Capabilities
- None.

## Impact

- **Parent Wave**: `openspec/changes/epic-6-element-shapes-wave-2-cap-presets-and-cli/`
- **Depends on**: None (first phase of Wave 2)
- **Downstream consumers**: `epic-6-element-shapes-wave-2-phase-2-surface-presets-and-snapshots`, `epic-6-element-shapes-wave-2-phase-3-cli-caps-subcommand`, Wave 3 TUI Settings Cap Style selector
- **Verification**: `cargo test --lib config::cap_shapes`, `cargo clippy --all-targets -- -D warnings`
