# Design

## Context

See `proposal.md` and parent wave `openspec/changes/epic-2-workbench-themes-wave-3-color-theme-catalog/design.md` (Decision 4).

Phase 1 authored the 16 canonical `ThemeKind::Color` palettes (`src/config/palettes.rs`) and Phase 2 wired all 26 built-in themes (`6 Layout`, `16 Color`, `4 Compound`) into `builtin_presets()` in `src/config/presets.rs`. Phase 3 closes Wave 3 with comprehensive multi-color-level downsampling verification, full 26-preset CLI `preview --preset` E2E coverage, and curated dark/light/powerline/compound golden snapshots.

## Goals / Non-Goals

**Goals:**
- Verify downsampling legibility (`Truecolor`, `Ansi256`, `Basic16`, `None`) across all 16 `Color` and 4 `Compound` built-in themes under both `use_theme_bg: false` and `use_theme_bg: true`, asserting non-collapse of `fg`, `info`, `success`, `warning`, and `critical` against `palette.bg` at both `Ansi256` and `Basic16`.
- Verify `agy-statusline preview --scenario working --preset <id>` exits 0 for all 26 built-in preset IDs (plus `--plain` and color-mode ANSI checks on representative `Layout`, dark/light `Color`, and `Compound` presets).
- Lock down curated Wave 3 golden snapshots in `tests/snapshots/render_engine/` without altering any of the 6 legacy golden snapshots.

**Non-Goals:**
- Adding 20+ redundant golden snapshots for every single built-in theme (curated representative coverage keeps snapshot maintenance lean).
- Redesigning TUI `[Themes]` chrome or swatches (deferred to Wave 4).

## Decisions

### Decision 1: Downsampling Non-Collapse Verification Matrix
- **Choice:** Add dedicated tests in `tests/render_width_color_style.rs` verifying:
  1. For all 16 `Color` presets and 3 palette-bearing `Compound` showcases, `downsample_color(token, level) != downsample_color(bg, level)` at both `ResolvedColorLevel::Ansi256` and `ResolvedColorLevel::Basic16` for `fg`, `info`, `success`, `warning`, and `critical`.
  2. For all 16 `Color` presets (applied to `default`) and all 4 `Compound` presets across `Truecolor`, `Ansi256`, `Basic16`, and `None` under both `use_theme_bg: false` and `use_theme_bg: true`: plain-text/width parity holds, `ColorLevel::None` emits zero `\x1b[`, `use_theme_bg: false` omits `48;` background SGR escapes on `Color` presets, and `use_theme_bg: true` emits expected `48;2;` / `48;5;` / Basic-16 background codes (`40..=47` or `100..=107`).
- **Rationale:** Directly proves dark and light palettes remain legible on older 256-color and 16-color terminals as well as truecolor terminals, and verifies Wave 2's `use_theme_bg` transparency contract across the entire catalog.

### Decision 2: Curated Golden Snapshot Set
- **Choice:** Preserve the 6 legacy snapshot files unchanged and add 10 curated Wave 3 golden snapshots in `tests/snapshots/render_engine/` (100-column `Working` scenario, deterministic `RenderOptions` with `home_dir = "/Users/dev"`):
  1. `preset_powerline_working_100.snap` (`Truecolor`)
  2. `preset_kanagawa-wave_working_100.snap` (`Truecolor`, `use_theme_bg: false`)
  3. `preset_kanagawa-lotus_working_100.snap` (`Truecolor`, `use_theme_bg: true` to lock down light surface fill)
  4. `preset_catppuccin-latte_working_100.snap` (`Truecolor`, `use_theme_bg: false`)
  5. `preset_gruvbox-light_working_100.snap` (`Truecolor`, `use_theme_bg: true`)
  6. `preset_kanagawa-powerline_working_100.snap` (`Truecolor`)
  7. `preset_kanagawa-powerline_working_100_ansi256.snap` (`Ansi256`)
  8. `preset_kanagawa-powerline_working_100_basic16.snap` (`Basic16`)
  9. `preset_tokyo-night-detailed_working_100.snap` (`Truecolor`, 2-line)
  10. `preset_catppuccin-compact_working_100.snap` (`Truecolor`, narrow-priority 1-line)
- **Rationale:** Covers every Wave 3 category—new `powerline` layout, flagship dark & light Kanagawa, other light themes, both transparent and surface-filled `use_theme_bg` modes, all 3 `Compound` showcases, and `Truecolor` / `Ansi256` / `Basic16` SGR serialization—while keeping snapshot count compact.

### Decision 3: Full 26-Preset CLI `preview --preset` E2E Coverage
- **Choice:** Add an E2E test in `tests/cli_e2e.rs` iterating all 26 IDs from `builtin_presets()`, verifying `preview --scenario working --preset <id> --width 100` exits `0` with non-empty stdout and zero stderr, plus verifying styled ANSI output (under `COLORTERM=truecolor`) vs. escape-free `--plain` output on representative `Layout` (`powerline`, `nerd-font`), dark/light `Color` (`kanagawa-wave`, `kanagawa-lotus`), and `Compound` (`kanagawa-powerline`, `tokyo-night-detailed`, `catppuccin-compact`) presets.
- **Rationale:** Guarantees end-to-end CLI discoverability and rendering parity for every single built-in ID.

## Risks / Trade-offs

- **[A light or dark palette token could collide with `palette.bg` when downsampled to `Basic16`]** → If the downsampling test detects any collision (e.g., a muted/warm yellow or dark-green mapping to the same `BasicColor` as `bg`), adjust only that colliding token in `src/config/palettes.rs` to the closest non-colliding official token from the same upstream palette, preserve Phase 1's WCAG contrast invariants, and record a micro-decision via `decisions.py`.
- **[Running 26 subprocesses in `tests/cli_e2e.rs`]** → `agy-statusline preview --scenario working` is a pure in-memory fast path (~5–10ms per process), so 26 invocations complete in well under 1 second total.
