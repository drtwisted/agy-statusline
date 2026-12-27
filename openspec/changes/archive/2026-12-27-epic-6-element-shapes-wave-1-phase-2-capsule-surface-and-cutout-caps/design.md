# Design

## Context

See `proposal.md` and the parent wave design (`openspec/changes/epic-6-element-shapes-wave-1-surface-and-shape-engine/design.md`). Phase 1 landed `CapsuleFillMode`, `CapJoinMode`, and contrast-verified `ThemePalette.surface` / `surface_alt` across all 16 built-in Color palettes. Phase 2 builds the pure cap-classification, capsule-mode surface cascade, separator `bg` isolation, automatic inward cutout inversion, and Nerd Font Off degradation primitives in `src/render/caps.rs`, `src/render/style.rs`, `src/render/pipeline.rs`, and `src/render/mod.rs`—ready for Phase 3's layout-engine wiring.

## Goals / Non-Goals

**Goals:**
- Add pure solid-cap classification and inward cutout geometry helpers in `src/render/caps.rs`: `is_solid_cap_glyph`, `contains_solid_cap_glyph`, `is_inward_cutout_cap`, `thin_divider_for_solid_cap`, and `cutout_fg_for_globals`.
- Add side-aware cap styling (`resolve_cap_style_for_symbol` and `resolve_cap_for_slot_on_side`) so inward cutout solid caps invert automatically (`fg = cutout_fg, bg = widget.bg`, or explicit `fg` on `widget.bg`) while outward caps pill-blend (`fg = widget.bg, bg = outer_bar_bg`), keeping existing `resolve_cap_style_for_fg` and `resolve_cap_for_slot` backward-compatible.
- Add capsule-mode activation and surface resolution primitives in `src/render/style.rs`: `DEFAULT_CAPSULE_SURFACE_BG` (`Ansi256(237)`), `DEFAULT_CAPSULE_SURFACE_ALT_BG` (`Ansi256(239)`), `is_capsule_mode_active`, `resolve_element_bg`, `resolve_separator_style_for_capsule_mode`, and capsule-surface context flags on `SpanStyleContext` (`capsule_active`, `alt_surface` via `with_capsule_surface`).
- Add `capsule_mode: bool` awareness to `StandardSeparatorRenderer` / `SeparatorSlotContext` (defaulting safely so existing callers stay unchanged until Phase 3 wires `layout.rs`).
- Re-export new public helpers cleanly from `src/render/mod.rs` and cover all behaviors with unit and integration tests.

**Non-Goals:**
- Wiring capsule mode, chained transitions, `MergeMode` outer capsules, or `CenterMode` post-mirror re-evaluation into `src/render/layout.rs` (Phase 3).
- Built-in preset updates, CLI commands, or TUI changes (Waves 2 and 3).

## Decisions

### Decision 1: Side-aware cap styling overloads preserving backward compatibility
- **Choice**: Keep existing `resolve_cap_style_for_fg` and `resolve_cap_for_slot` signatures intact (for outward/non-side-specific callers and tests) and introduce `resolve_cap_style_for_symbol(symbol, side, explicit_fg, globals, widget_base_style)` and `resolve_cap_for_slot_on_side(raw_symbol, side, explicit_fg, globals, widget_base_style, mirror_glyphs, nerd_font)` in `src/render/caps.rs`. Evaluate `is_inward_cutout_cap(&oriented, side)` **after** optional `mirror_cap_str` reflection so `CenterMode::Mirror` on right-half slots automatically evaluates cutout geometry on the post-mirror glyph!
- **Rationale**: Keeps Phase 2 strictly additive with zero breakage in `src/render/layout.rs` before Phase 3 switches `layout.rs` over to `resolve_cap_for_slot_on_side`.
- **Alternatives considered**:
  - *Changing `resolve_cap_for_slot` signature in-place*: rejected because Phase 2 intentionally keeps `layout.rs` untouched until Phase 3 wires full layout integration.

### Decision 2: Extend `SpanStyleContext` with `capsule_active` and `alt_surface`
- **Choice**: Add `pub capsule_active: bool` and `pub alt_surface: bool` to `SpanStyleContext` (initialized to `false` by `SpanStyleContext::new(...)`, settable via `with_capsule_surface(self, active: bool, alt_surface: bool) -> Self`), and route `resolve_widget_base_style_with_context` and `resolve_span_style_with_context` through `resolve_element_bg(instance, globals, inherited, ctx.capsule_active, ctx.alt_surface)`.
- **Rationale**: Every style resolution call already accepts `SpanStyleContext`, so Phase 3 can activate capsule fills and alternating `surface`/`surface_alt` per segment with a single builder call while all existing callers automatically stay in legacy mode (`capsule_active: false`).
- **Alternatives considered**:
  - *Duplicating all style functions with `_capsule` suffixes*: rejected because it doubles public API surface and invites precedence drift between widget base and span style resolution.

### Decision 3: Explicit `thin_divider_for_solid_cap` and complete solid/inward glyph tables
- **Choice**:
  - `is_solid_cap_glyph(ch)`: solid Powerline PUA (`U+E0B0`, `U+E0B2`, `U+E0B4`, `U+E0B6`, `U+E0B8`, `U+E0BA`, `U+E0BC`, `U+E0BE`, `U+E0C0`, `U+E0C2`, `U+E0C4`, `U+E0C6`, `U+E0C8`, `U+E0CA`, `U+E0CC`, `U+E0CE`, `U+E0D2`, `U+E0D4`), half-blocks (`▌`, `▐`), and corner triangles (`◢`, `◣`, `◤`, `◥`).
  - `is_inward_cutout_cap(symbol, side)`: checks sanitized chars against right-pointing/left-filled solids on `CapSide::Start` (`U+E0B0`, `U+E0B4`, `U+E0B8`, `U+E0BC`, `U+E0C0`, `U+E0C4`, `U+E0C8`, `U+E0CC`, `U+E0D4`, `▌`, `◤`, `◣`) and left-pointing/right-filled solids on `CapSide::End` (`U+E0B2`, `U+E0B6`, `U+E0BA`, `U+E0BE`, `U+E0C2`, `U+E0C6`, `U+E0CA`, `U+E0CE`, `U+E0D2`, `▐`, `◥`, `◢`).
  - `thin_divider_for_solid_cap(symbol)`: maps `U+E0B0 -> "\u{e0b1}"`, `U+E0B2 -> "\u{e0b3}"`, `U+E0B4 -> "\u{e0b5}"`, `U+E0B6 -> "\u{e0b7}"`, `U+E0B8 -> "\u{e0b9}"`, `U+E0BA -> "\u{e0bb}"`, `U+E0BC -> "\u{e0bd}"`, `U+E0BE -> "\u{e0bf}"`, `U+E0C0 -> "\u{e0c1}"`, `U+E0C2 -> "\u{e0c3}"`, `U+E0C4 -> "\u{e0c5}"`, `U+E0C6 -> "\u{e0c7}"`, fallback `"│"`.
  - `cutout_fg_for_globals(globals)`: `outer_bar_bg(globals).or_else(|| globals.palette.as_ref().and_then(|p| p.bg)).unwrap_or(ColorSpec::Basic(BasicColor::Black))`.
- **Rationale**: Centralizes all Powerline/shape geometry tables in `src/render/caps.rs` so Phase 3 chained Powerline boundaries and TUI previews reuse one single source of truth.

## Risks / Trade-offs

- **Multi-character cap strings containing mixed symbols** → Mitigation: `contains_solid_cap_glyph` and `is_inward_cutout_cap` sanitize ANSI escapes/controls first and check whether any glyph matches; `thin_divider_for_solid_cap` inspects the first solid cap glyph in the sanitized string (or falls back to `"│"`).
- **Explicit `separator` widget in capsule mode** → Mitigation: In `StandardSeparatorRenderer`, when `ctx.capsule_mode` is `true`, both default/override separators and explicit `separator` widgets without explicit `instance.bg` use `outer_bar_bg(ctx.globals)` instead of `globals.bg`, while `ctx.capsule_mode == false` preserves exact legacy behavior.
