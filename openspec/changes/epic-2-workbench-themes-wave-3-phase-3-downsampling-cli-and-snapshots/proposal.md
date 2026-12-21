# Proposal

## Why

With all 26 built-in themes (`6 Layout`, `16 Color`, `4 Compound`) wired into `PresetCatalog`, Wave 3 must prove that every dark and light palette downsamples cleanly across `Truecolor`, `Ansi256`, `Basic16`, and `None`, works end-to-end via `agy-statusline preview --preset <id>`, and locks down curated golden snapshots before Wave 4 builds the `[Themes]` TUI browser on top of them.

## What Changes

- Add multi-color-level downsampling & legibility verification tests in `tests/render_width_color_style.rs` and/or `tests/render_engine_integration.rs`:
  - Verify all 16 `Color` themes (paired with `default` layout) and all 4 `Compound` themes across `Truecolor`, `Ansi256`, `Basic16`, and `None` under both `use_theme_bg: false` (transparent terminal default) and `use_theme_bg: true` (surface fill).
  - Assert that downsampled `fg`, `info`, `success`, `warning`, and `critical` tokens remain distinct from downsampled `palette.bg` at both `Ansi256` and `Basic16`, that `ColorLevel::None` emits zero SGR escapes, and that display-width/hit-test invariants hold across all levels.
  - Tune any borderline palette hex within its upstream palette family only if downsampling verification exposes a foreground/background collision.
- Add CLI `preview --preset <id>` E2E verification in `tests/cli_e2e.rs`:
  - Verify `agy-statusline preview --scenario working --preset <id>` exits `0` across every built-in preset ID (including `powerline`, legacy `nerd-font`, dark/light `Color` themes like `kanagawa-wave` and `kanagawa-lotus`, and `Compound` showcases like `kanagawa-powerline`, `tokyo-night-detailed`, and `catppuccin-compact`), emitting ANSI SGR in color mode and zero escapes with `--plain`.
- Add curated Wave 3 golden snapshots in `tests/snapshots/render_engine/` and snapshot assertions in `tests/render_engine_integration.rs`:
  - Preserve the 6 legacy golden snapshots unchanged and add representative snapshots covering `powerline`, dark/light Kanagawa (`kanagawa-wave`, `kanagawa-lotus`), `catppuccin-latte` / `gruvbox-light`, `kanagawa-powerline` (Truecolor, Ansi256, Basic16), `tokyo-night-detailed`, and `catppuccin-compact`.

## Capabilities

### New Capabilities
- None.

### Modified Capabilities
- `community-theme-catalog`: Multi-color-level downsampling legibility, CLI `preview --preset` compatibility, and curated dark/light/compound golden snapshot verification.

## Impact

- **Parent Wave:** `openspec/changes/epic-2-workbench-themes-wave-3-color-theme-catalog/`
- **Depends on:** `epic-2-workbench-themes-wave-3-phase-2-layouts-compounds-and-catalog`.
- **Consumed by:** Wave 4 (`epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux`).
- **Files:** `tests/render_width_color_style.rs`, `tests/render_engine_integration.rs`, `tests/cli_e2e.rs`, `tests/snapshots/render_engine/*.snap` (and `src/config/palettes.rs` only if downsampling reveals a collision).
