# Proposal

## Why

The built-in preset catalog currently contains 26 presets and has no pilled layouts or compound themes exercising Wave 1's global/per-widget caps, auto pill-blending, and viewport-midpoint `center_mode` mirroring. Shipping curated pilled presets gives users ready-to-use capsule styles out of the box and dogfoods the full Wave 1 rendering pipeline across all color levels and Nerd Font modes.

## What Changes

- Expand `builtin_presets()` in `src/config/presets.rs` from 26 to 31 built-in presets in deterministic `Layout -> Color -> Compound` order:
  - **Layout (7th layout):** `pilled` — single-line rounded capsule layout (`start_cap: "\u{e0b6}"`, `end_cap: "\u{e0b4}"`, `default_separator: Some(" ")`, `default_padding: PaddingSpec::uniform(0)`, subtle neutral dark pill surface `ColorSpec::Ansi256(237)` on content widgets, no hardcoded `options.icon`).
  - **Compound (5th–8th compounds):**
    - `catppuccin-pilled`: `pilled` layout + `palette_catppuccin_mocha()` + elevated Surface0 (`#313244`) widget pill backgrounds with Catppuccin semantic accent foregrounds.
    - `tokyo-night-pilled`: `pilled` layout + `palette_tokyo_night()` + elevated surface (`#292e42`) widget pill backgrounds with Tokyo Night semantic accent foregrounds.
    - `kanagawa-pilled`: `pilled` layout + `palette_kanagawa_wave()` + elevated SumiInk4 (`#363646`) widget pill backgrounds with Kanagawa semantic accent foregrounds.
    - `center-pilled`: `center_mode: CenterMode::Mirror` showcase with directional caps (`start_cap: "\u{e0b6}"`, `end_cap: "\u{e0b0}"`, mirroring right of viewport midpoint to `"\u{e0b2}".."\u{e0b4}"`), balanced left/right telemetry across `flex_spacer`, `palette_catppuccin_mocha()`, and Surface0 (`#313244`) widget pill backgrounds.
- Update catalog count/order assertions (`26` -> `31`) and add thorough verification tests for:
  - WCAG contrast (`>= 4.5:1` primary fg, `>= 3.0:1` semantic widget accents) against elevated pill surfaces.
  - Multi-color-level downsampling (`Truecolor`, `Ansi256`, `Basic16`, `None`) under both `use_theme_bg: false` and `true` with zero foreground/background collapse.
  - Deterministic Nerd Font Off rendering emitting zero BMP PUA (`U+E000..=U+F8FF`) codepoints.
  - `agy-statusline preview --preset <id>` exit-0 coverage for all 31 built-ins and curated golden render snapshots for the new pilled themes.

## Capabilities

### New Capabilities

### Modified Capabilities
- `community-theme-catalog`: Add 5 curated built-in pilled themes (`pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, `center-pilled`) with contrast, downsampling, Nerd Font Off parity, CLI preview compatibility, and golden snapshots.

## Impact

- Parent wave: `openspec/changes/epic-5-themes-and-caps-wave-3-theme-sharing-and-pills/`
- Depends on: Wave 1 (`element-caps-and-center-mode`)
- Consumed by: `epic-5-themes-and-caps-wave-3-phase-3-tui-theme-export-import-modals` and end users browsing the `Themes` catalog
- Target files: `src/config/presets.rs`, render snapshot/downsampling tests, CLI preview tests, and any existing tests asserting `builtin_presets().len() == 26`.
