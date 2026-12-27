# Design

## Context

See `proposal.md` and the parent wave design (`openspec/changes/epic-6-element-shapes-wave-1-surface-and-shape-engine/design.md`) for full motivation. Phase 1 establishes the `schemaVersion: 1` data model, contrast-verified elevated surfaces for all 16 built-in Color palettes, orthogonal `VisualGlobals` propagation, and portable `.json` / `agyt1z:` share parity without changing rendering behavior yet (rendering changes land in Phases 2 and 3).

## Goals / Non-Goals

**Goals:**
- Introduce `CapsuleFillMode` (`Auto` default, `On`, `Off`) and `CapJoinMode` (`Standalone` default, `Chained`) in `src/config/schema.rs` (re-exported via `src/config/mod.rs`) with `snake_case` serde, `as_str()`, and `is_default()`/`is_auto()`/`is_standalone()` skip helpers so defaults omit cleanly in JSON.
- Add optional `surface: Option<ColorSpec>` and `surface_alt: Option<ColorSpec>` to `ThemePalette` (updating `ThemePalette::is_empty()`).
- Populate polarity-appropriate, WCAG-verified `surface` and `surface_alt` colors across all 16 built-in `ThemeKind::Color` palettes in `src/config/palettes.rs` (`bg != surface != surface_alt`, `fg >= 4.5:1`, severity and widget accents `>= 3.0:1` on both surfaces).
- Propagate `capsule_fill` and `cap_join` through `VisualGlobals` (`From<&GlobalConfig>`, `Default`, `apply_layout_to`) while keeping `ThemeKind::Color` focused on color/palette tokens (`surface`, `surface_alt`) and preserving terminal preferences (`use_theme_bg`, `nerd_font`, `color_level`, `number_format`).
- Ensure all existing struct literals across `src/` and `tests/` compile cleanly and add comprehensive unit and integration tests for schema, presets, palette contrast, and `.json` / `agyt1z:` theme sharing.

**Non-Goals:**
- Runtime rendering of capsule fills, separator `bg` isolation, cutout cap inversion, or chained Powerline transitions (deferred to Phases 2 and 3).
- Built-in preset catalog changes or CLI/TUI changes (deferred to Waves 2 and 3).

## Decisions

### Decision 1: Additive `schemaVersion: 1` enums with default-skip predicates
- **Choice**: Define `CapsuleFillMode` (`#[default] Auto`, `On`, `Off`) with `is_auto(&self) -> bool` and `as_str(self) -> &'static str`, and `CapJoinMode` (`#[default] Standalone`, `Chained`) with `is_standalone(&self) -> bool` and `as_str(self) -> &'static str`, both using `#[serde(rename_all = "snake_case")]`. Attach `#[serde(skip_serializing_if = "CapsuleFillMode::is_auto")]` and `#[serde(skip_serializing_if = "CapJoinMode::is_standalone")]` on both `GlobalConfig` and `VisualGlobals` (mirroring `CenterMode::is_off`).
- **Rationale**: Keeps existing serialized configs and snapshots untouched when defaults are used, preserves full backward compatibility for legacy `schemaVersion: 1` configs, and avoids schema version churn.
- **Alternatives considered**:
  - *Always serializing `capsule_fill` and `cap_join`*: rejected because it introduces unnecessary diff noise in existing configs and golden snapshots.

### Decision 2: Polarity-aware elevated `surface` and `surface_alt` tokens across all 16 palettes
- **Choice**: Add `surface: ColorSpec` and `surface_alt: ColorSpec` to `PaletteSpec` in `src/config/palettes.rs` and assign authentic theme-native elevated surface shades (lighter than `bg` for the 13 dark palettes, subtly darker/warmer/cooler than `bg` for the 3 light palettes: `kanagawa-lotus`, `catppuccin-latte`, `gruvbox-light`) that satisfy:
  - `bg != surface`, `bg != surface_alt`, `surface != surface_alt`
  - `contrast_ratio(fg, surface) >= 4.5` and `contrast_ratio(fg, surface_alt) >= 4.5`
  - Every severity (`info`, `success`, `warning`, `critical`) and every `palette.widgets` entry meets `>= 3.0` contrast against both `surface` and `surface_alt`.
  - Keep `surface` and `surface_alt` visibly distinct from `bg` while staying well within each theme's native surface hierarchy (e.g., Catppuccin Surface0/Surface1, Kanagawa sumiInk4/sumiInk5, Tokyo Night bg_highlight/terminal_black, Gruvbox bg1/bg2, Rose Pine surface/overlay, Nord Polar Night nord1/nord2, Dracula Current Line/subtle step, Everforest bg1/bg2, One Dark elevated slate).
- **Rationale**: Ensures chained Powerline bars and standalone pills look authentic to each theme while mathematically guaranteeing readable foregrounds and widget accents on both dark and light terminals.
- **Alternatives considered**:
  - *Computing `surface` / `surface_alt` procedurally by RGB shifting `bg`*: rejected because procedural shifts lose authentic theme hues (e.g., Catppuccin's lavender-tinted surfaces or Gruvbox's warm charcoal tones) and can violate WCAG contrast on lower-contrast accents.

### Decision 3: Structural ownership of `capsule_fill` and `cap_join` in `VisualGlobals`
- **Choice**: Include `capsule_fill` and `cap_join` in `VisualGlobals::apply_layout_to()` (and thus `ThemeKind::Layout` and `ThemeKind::Compound`), while `VisualGlobals::apply_color_to()` updates `palette` (which includes `surface` and `surface_alt`) without touching `capsule_fill` or `cap_join`.
- **Rationale**: Whether elements render as filled capsules or chained Powerline strips is structural layout geometry, whereas what colors fill those surfaces belongs to the `ThemeKind::Color` palette. This preserves clean orthogonal Layout × Color composition.
- **Alternatives considered**:
  - *Updating `capsule_fill` in `apply_color_to()`*: rejected because switching color themes would unexpectedly alter a user's chosen capsule layout style.

## Risks / Trade-offs

- **Tight contrast margins on certain light/muted palettes (`kanagawa-lotus`, `catppuccin-latte`, `gruvbox-light`, `nord`, `rose-pine`)** → Mitigation: Choose authentic theme surface steps whose relative luminance preserves >= `4.5:1` for `fg` and >= `3.0:1` for every severity and widget token (adjusting surface depth within the theme's authentic surface ramp rather than weakening existing accents unless strictly necessary, and verifying all 16 palettes with the extended WCAG test in `src/config/palettes.rs`).
- **Struct literal updates in existing tests/modules** → Mitigation: Any non-`..Default::default()` struct literal for `ThemePalette`, `GlobalConfig`, or `VisualGlobals` in `src/` or `tests/` will be caught immediately by `cargo test` and `cargo clippy --all-targets -- -D warnings` and updated to include the new fields or `..Default::default()`.
