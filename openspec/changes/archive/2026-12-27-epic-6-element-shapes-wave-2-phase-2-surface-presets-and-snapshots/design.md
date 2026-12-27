# Design

## Context

See `proposal.md` and `openspec/changes/epic-6-element-shapes-wave-2-cap-presets-and-cli/design.md`. With Wave 1's capsule surface engine and Wave 2 Phase 1's curated `cap_shapes` catalog in place, Phase 2 refactors the built-in pilled and Powerline presets in `src/config/presets.rs` so they are 100% surface-driven with zero hardcoded per-widget `bg` overrides, and updates the affected test assertions and golden snapshots.

## Goals / Non-Goals

**Goals:**
- Delete `with_pill_bg()` from `src/config/presets.rs` so `pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, and `center-pilled` leave every widget's `bg: None` and inherit `palette.surface` (or neutral `Ansi256(237)` fallback on unstyled `pilled`) automatically—including for any newly added widget and when switching `ThemeKind::Color` presets.
- Upgrade `builtin_powerline()` (and therefore `builtin_kanagawa_powerline()`) to `cap_join: CapJoinMode::Chained`, `end_cap: Some("\u{e0b0}")`, `default_padding: PaddingSpec::uniform(1)`, and `default_separator: None` (matching the `"powerline"` cap-shape recipe, while leaving legacy `nerd-font` on `" \u{e0b1} "`).
- Update affected unit, integration, downsampling, CLI preview, and golden snapshot tests across `src/config/presets.rs`, `tests/config_presets_and_transfer.rs`, `tests/render_width_color_style.rs`, `tests/render_engine_integration.rs`, `tests/cli_e2e.rs`, and `tests/snapshots/` (`preset_powerline_working_100.snap` and `preset_kanagawa-powerline_working_100*.snap`), preserving all 6 legacy non-powerline golden snapshots (`default`, `minimal`, `compact`, `detailed`, `high-contrast`, `nerd-font`) and the 5 pilled golden snapshots cleanly.

**Non-Goals:**
- Adding new preset IDs beyond the existing 31 built-in presets.
- Implementing the `agy-statusline caps` CLI subcommand (Phase 3).

## Decisions

### Decision 1: Delete `with_pill_bg()` and keep all 5 pilled presets surface-driven
- **Choice**: Remove `with_pill_bg()` completely from `src/config/presets.rs` and construct `pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, and `center-pilled` with `widget.bg = None` and `capsule_fill: CapsuleFillMode::Auto`.
- **Rationale**: Every built-in `Color` palette's `surface` matches the exact surface color those presets previously hardcoded (`#313244` Catppuccin Mocha, `#292e42` Tokyo Night, `#363646` Kanagawa Wave, `Ansi256(237)` unstyled neutral), so default rendering stays identical while enabling orthogonal Color switching and automatic fill on newly added widgets.

### Decision 2: Upgrade `powerline` and `kanagawa-powerline` to `CapJoinMode::Chained`
- **Choice**: Configure `builtin_powerline()` with `cap_join: CapJoinMode::Chained`, `end_cap: Some("\u{e0b0}".to_owned())`, `default_padding: PaddingSpec::uniform(1)`, and `default_separator: None` (inherited by `builtin_kanagawa_powerline()`), updating their description and golden snapshots accordingly.
- **Rationale**: Makes the flagship Powerline presets showcase Wave 1's alternating `surface`/`surface_alt` chained transitions natively while legacy `nerd-font` keeps the thin `\u{e0b1}` separator style.

## Risks / Trade-offs

- **Existing tests asserting `widget.bg.is_some()` on pilled presets or `\u{e0b1}` on `powerline`/`kanagawa-powerline`** → Mitigation: Audit and update `tests/config_presets_and_transfer.rs`, `tests/render_width_color_style.rs`, `tests/render_engine_integration.rs`, `tests/cli_e2e.rs`, and `tests/snapshots/` so they verify surface-backed rendering (e.g., `widget.bg.is_none()` on preset definitions, resolved `palette.surface`/`surface_alt` fills in rendered runs, `\u{e0b0}` chained arrows on `powerline`/`kanagawa-powerline`, and `\u{e0b1}` preserved on `nerd-font`).
