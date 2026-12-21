# Proposal

## Why

Wave 3 of `epic-2-workbench-themes` introduces 16 curated Linux/Neovim/terminal `Color` themes led by all three Kanagawa variants (`Wave`, `Dragon`, `Lotus`). Keeping the 16 canonical `ThemePalette` definitions and their contrast/completeness invariants in a dedicated `src/config/palettes.rs` module isolates palette authoring from catalog reclassification and snapshot verification.

## What Changes

- Create `src/config/palettes.rs` and wire it into `src/config/mod.rs`:
  - Define canonical `ThemePalette` builders and `ThemeKind::Color` `Preset` constructors for all 16 built-in themes in deterministic order:
    - **Kanagawa:** `kanagawa-wave`, `kanagawa-dragon`, `kanagawa-lotus` (`"light"`)
    - **Catppuccin:** `catppuccin-mocha`, `catppuccin-macchiato`, `catppuccin-latte` (`"light"`)
    - **Tokyo Night:** `tokyo-night`, `tokyo-night-storm`
    - **Gruvbox:** `gruvbox-dark`, `gruvbox-light` (`"light"`)
    - **Rose Pine:** `rose-pine`, `rose-pine-moon`
    - **Classics:** `nord`, `dracula`, `everforest-dark`, `one-dark`
  - Populate all 8 base/severity tokens (`fg`, `bg`, `muted`, `separator`, `info`, `success`, `warning`, `critical`), all 8 canonical `WidgetCategory::id()` accents, and 12 targeted per-widget overrides (`agent_state`, `cwd`, `memory`, `git_status`, `git_worktree`, `model`, `context_window`, `context_bar`, `quota`, `cost`, `tokens`, `session_clock`) using the canonical upstream hex table in `epic-2-workbench-themes-wave-3-color-theme-catalog/design.md`.
  - Expose `builtin_color_presets() -> Vec<Preset>` plus named palette helpers (`palette_kanagawa_wave()`, `palette_tokyo_night()`, `palette_catppuccin_mocha()`, etc.) for reuse by Phase 2 `Compound` showcase presets.
- Add unit tests in `src/config/palettes.rs` verifying all 16 IDs, empty `lines` and `title: None`, accurate `"dark"`/`"light"` tags, full 8-token / 8-category / 12-widget completeness, WCAG relative-luminance contrast ratios against `palette.bg`, and distinctness of adjacent same-line widget accents.

## Capabilities

### New Capabilities
- `community-theme-catalog`: Canonical 16 built-in `ThemeKind::Color` palettes and their completeness/contrast invariants.

### Modified Capabilities
- None (wiring into `builtin_presets()` happens in Phase 2 so Phase 1 compiles and tests cleanly without breaking existing 6-preset assertions).

## Impact

- **Parent Wave:** `openspec/changes/epic-2-workbench-themes-wave-3-color-theme-catalog/`
- **Depends on:** None within Wave 3 (uses Wave 2 `ThemePalette`, `ThemeKind`, and `Preset` types already on `main`).
- **Consumed by:** `epic-2-workbench-themes-wave-3-phase-2-layouts-compounds-and-catalog` and `epic-2-workbench-themes-wave-3-phase-3-downsampling-cli-and-snapshots`.
- **Files:** `src/config/palettes.rs` (new), `src/config/mod.rs` (module export).
