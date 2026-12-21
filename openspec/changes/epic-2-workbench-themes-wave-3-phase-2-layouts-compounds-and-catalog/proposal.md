# Proposal

## Why

Once Phase 1 lands the 16 canonical `ThemeKind::Color` palettes in `src/config/palettes.rs`, the built-in catalog in `src/config/presets.rs` must expose all 26 themes in deterministic `Layout -> Color -> Compound` order, add the universal-icon `powerline` layout, reclassify legacy `nerd-font` as `Layout`, ship the 3 curated `Compound` showcases alongside `high-contrast`, and update existing 6-preset assertions and TUI `[Themes]` tests cleanly.

## What Changes

- Update `src/config/presets.rs`:
  - Add `builtin_powerline()` (`ThemeKind::Layout`): single-line Powerline `\u{e0b1}` separator layout with no hardcoded per-widget `options.icon`, relying on Wave 2's universal Nerd Font icons.
  - Reclassify `builtin_nerd_font()` from `ThemeKind::Compound` to `ThemeKind::Layout`, preserving its exact ID (`"nerd-font"`), `"nerd-font"` tag, Powerline separator, and explicit glyph options so legacy callers and snapshots remain backward-compatible while composing orthogonally with any `Color` theme.
  - Add 3 `ThemeKind::Compound` showcase presets alongside `high-contrast`: `kanagawa-powerline` (`powerline` + `kanagawa-wave`), `tokyo-night-detailed` (`detailed` + `tokyo-night`), and `catppuccin-compact` (`compact` + `catppuccin-mocha`).
  - Assemble `builtin_presets()` in deterministic 26-preset order: 6 `Layout` (`default`, `minimal`, `compact`, `detailed`, `powerline`, `nerd-font`) -> 16 `Color` (`builtin_color_presets()`) -> 4 `Compound` (`high-contrast`, `kanagawa-powerline`, `tokyo-night-detailed`, `catppuccin-compact`), keeping `default`, `minimal`, `compact`, `detailed` at indices `0..4`.
- Update catalog, render, widget, and TUI tests for the expanded 26-preset catalog:
  - `src/config/presets.rs` unit tests and `tests/config_presets_and_transfer.rs` (26 presets, `by_kind` counts `6 / 16 / 4`, user override of both legacy and color built-ins, orthogonal `Layout` + `Color` composition including `powerline` and `nerd-font`).
  - `tests/render_engine_integration.rs` (update `presets.len()` check and keep existing 6 legacy golden snapshots intact without generating 20 unwanted snapshot files yet; Phase 3 adds curated Wave 3 snapshots).
  - `tests/widgets_git_layout_and_catalog.rs`, `tests/tui_welcome_themes_host_dialogs.rs`, and `tests/tui_e2e_workbench.rs` (scroll user preset into view if needed in `[Themes]` 160x45 tests).

## Capabilities

### New Capabilities
- None.

### Modified Capabilities
- `config-presets-and-import-export`: Expand embedded `builtin_presets()` to 26 categorized `Layout`, `Color`, and `Compound` presets while preserving all legacy preset IDs and user override semantics.
- `community-theme-catalog`: Wire `powerline` Layout, reclassified `nerd-font` Layout, 16 `Color` themes, and 4 `Compound` themes into `PresetCatalog`.

## Impact

- **Parent Wave:** `openspec/changes/epic-2-workbench-themes-wave-3-color-theme-catalog/`
- **Depends on:** `epic-2-workbench-themes-wave-3-phase-1-color-theme-palettes`.
- **Consumed by:** `epic-2-workbench-themes-wave-3-phase-3-downsampling-cli-and-snapshots` and Wave 4 (`epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux`).
- **Files:** `src/config/presets.rs`, `tests/config_presets_and_transfer.rs`, `tests/render_engine_integration.rs`, `tests/widgets_git_layout_and_catalog.rs`, `tests/tui_welcome_themes_host_dialogs.rs`, `tests/tui_e2e_workbench.rs`.
