# Proposal

## Why

Isolating cap symbol resolution, auto pill-blend color math, directional glyph reflection for `CenterMode::Mirror`, and deterministic Nerd Font Off PUA degradation in a dedicated pure module keeps layout integration simple and enables exhaustive unit verification of every color, mirror, and PUA-free edge case.

## What Changes

- Create `src/render/caps.rs` (wired through `src/render/mod.rs` and `src/render/style.rs`) implementing:
  - Effective cap symbol resolution (`instance.{start|end}_cap` -> `globals.{start|end}_cap`, honoring `Some("")` suppression and stripping control/ANSI escapes).
  - `outer_bar_bg(globals)` (`palette.bg` when `use_theme_bg == true`, else `None`) and `resolve_cap_style` (explicit `instance`/`globals` cap fg -> auto pill-blend `cap.fg = widget.bg, cap.bg = outer_bar_bg` when `widget.bg` is present and distinct from `outer_bar_bg` -> transparent fallback `widget.fg` on `outer_bar_bg`).
  - Pure directional glyph mirror table (`mirror_cap_str`) covering Powerline/pill glyphs (`\u{e0b0}<->\u{e0b2}`, `\u{e0b4}<->\u{e0b6}`, etc.), half-blocks (`▌<->▐`), and paired brackets/chevrons/slashes with 1-to-1 equal display width.
  - Pure Nerd Font Off PUA degradation (`degrade_cap_for_nerd_font_off` and `degrade_separator_for_nerd_font_off`): solid PUA caps degrade to 1-cell `widget.bg` space when `has_distinct_widget_bg` else `""`; thin PUA separators map to deterministic ASCII/UTF-8 (`│`, `·`, `/`, `\`); any other BMP PUA (`U+E000..=U+F8FF`) strips cleanly.
- Add comprehensive unit tests in `src/render/caps.rs` and `src/render/style.rs` asserting auto pill-blending, same-bg safety fallback, explicit overrides, mirror symmetry & width invariance, and zero `U+E000..=U+F8FF` output under Nerd Font Off.

## Capabilities

### New Capabilities
- `element-caps-and-center-mode`: Pure cap color auto pill-blending with explicit overrides, directional glyph reflection, and deterministic Nerd Font Off PUA degradation.

### Modified Capabilities

## Impact

- Parent wave: `openspec/changes/epic-5-themes-and-caps-wave-1-caps-and-center-mode/`
- Depends on: `epic-5-themes-and-caps-wave-1-phase-1-caps-and-center-mode-schema`
- Consumed by: `epic-5-themes-and-caps-wave-1-phase-3-layout-caps-separators-and-center-mode`, Wave 2 (Symbol Picker preview & cap rendering), Wave 3 (Pilled themes)
- Target files: `src/render/caps.rs` (new), `src/render/style.rs`, `src/render/mod.rs`.
- Verification: `cargo test --lib render::`, `cargo clippy --all-targets -- -D warnings`.
