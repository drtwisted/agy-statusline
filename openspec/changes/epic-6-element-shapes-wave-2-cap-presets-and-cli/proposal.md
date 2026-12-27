# Proposal

## Why

Even with an automatic capsule surface and complete cap-geometry rendering from Wave 1, users still lack a single, simple recipe catalog and CLI workflow for turning any layout into a clean capped shape (paired pills, slants, arrows, trapezoids, brackets, single-symbol ribbons, or chained Powerline strips), and the existing built-in pilled presets still stamp hardcoded `widget.bg` overrides via `with_pill_bg()`—preventing orthogonal `Color` theme switching and leaving newly added widgets unstyled. Wave 2 delivers a reusable cap-shape catalog, refactors built-in pilled/Powerline presets onto `palette.surface`, and adds a concise CLI cap-shape shortcut.

## What Changes

- **Curated Cap Shape Catalog**:
  - Define a pure, reusable catalog of Cap Pair and Single-Symbol shape recipes (e.g., Rounded Pill, Powerline Arrow, Lower/Upper Slant, Trapezoid, Half-Block, Cutout Ribbon, Parallelogram, Outline Parens/Brackets/Chevrons, and Chained Powerline) with deterministic spacing/separator/padding defaults and Nerd Font Off descriptions/fallbacks.
- **Surface-Backed Built-In Presets**:
  - Refactor built-in `pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, `center-pilled` (and evaluate `powerline` / `kanagawa-powerline`) to use `palette.surface` + `capsule_fill` instead of hardcoded per-widget `with_pill_bg()` stamps so any `Color` preset composes dynamically with capped `Layout` presets and newly added widgets automatically inherit the shape.
  - Evaluate adding curated shape-showcase presets (such as slanted or chained Powerline layouts) while maintaining deterministic WCAG contrast, color downsampling, Nerd Font Off parity, and golden snapshots.
- **CLI Cap-Shape Quick-Apply**:
  - Add a CLI command/flags (under `agy-statusline config ...`) to list/apply curated cap shapes, set a custom cap pair or single-symbol shape (with fill/chained/center options), and preview/verify output cleanly without raw-mode side effects.
- **Handoff Output**: Tier 2 investigation will produce `specs/`, `design.md`, `tasks.md`, and proposal-only Tier 3 phase handoffs named `epic-6-element-shapes-wave-2-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `cap-shape-recipes-and-cli`: Curated Cap Pair and Single-Symbol shape recipe catalog, orthogonal shape application semantics, and CLI cap-shape configuration/listing commands.

### Modified Capabilities
- `community-theme-catalog`: Refactor built-in pilled/Powerline presets to rely on `palette.surface` + `capsule_fill` instead of hardcoded per-widget `bg` overrides, plus any added shape presets and golden snapshots.
- `cli-host-and-config-subcommands`: Add CLI cap-shape quick-apply / inspection subcommand contract.

## Impact

- **Parent Epic**: `openspec/changes/epic-6-element-shapes/`
- **Depends on**: `epic-6-element-shapes-wave-1-surface-and-shape-engine`
- **Consumed by**: `epic-6-element-shapes-wave-3-tui-cap-style-ux`
- **Primary modules**: `src/config/presets.rs`, `src/config/cap_shapes.rs` (or `src/config/` helper), `src/cli/args.rs`, `src/cli/config.rs`, `tests/` golden snapshots and CLI E2E tests
- **Open Questions to Investigate**:
  1. Which exact built-in Cap Pair, Single-Symbol Cutout, Outline, and Chained Powerline recipes should ship in the shared catalog, and how should applying a recipe update `default_padding` and `default_separator` (e.g., `0` and `" "` for standalone pills, `""` for chained Powerline)?
  2. When refactoring `pilled` and `*-pilled` presets off `with_pill_bg()`, should `pilled` (`ThemeKind::Layout`) leave `widget.bg: None` so it adapts to whichever `Color` palette is active (falling back to neutral `Ansi256(237)` when no palette is set), and how should `powerline` / `kanagawa-powerline` interact with chained transitions?
  3. What exact CLI command grammar best fits `src/cli/` (e.g., `agy-statusline config caps [preset|list|clear]` with `--start` / `--end` / `--single` / `--fill` / `--chained` / `--center-mode` flags)?
