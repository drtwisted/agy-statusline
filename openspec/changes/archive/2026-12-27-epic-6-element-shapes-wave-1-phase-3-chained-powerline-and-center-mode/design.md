# Design

## Context

See `proposal.md` and `openspec/changes/epic-6-element-shapes-wave-1-surface-and-shape-engine/design.md`. Phases 1 and 2 delivered `CapsuleFillMode`, `CapJoinMode`, `ThemePalette.surface`/`surface_alt`, solid-cap classification, inward cutout cap styling (`resolve_cap_for_slot_on_side`), `is_capsule_mode_active`, `resolve_element_bg`, `SpanStyleContext::with_capsule_surface`, and `SeparatorSlotContext.capsule_mode`. Phase 3 wires all of these primitives into `src/render/layout.rs` (and any small helper exports in `src/render/caps.rs` if needed for chained boundary resolution).

## Goals / Non-Goals

**Goals:**
- Wire per-capsule `capsule_active` and line-level `separator_capsule_mode` in `normalize_tokens()` inside `src/render/layout.rs`.
- Switch `src/render/layout.rs` outer cap resolution from `resolve_cap_for_slot` to `resolve_cap_for_slot_on_side` (both during initial normalization and inside `apply_center_mode_caps`).
- Implement `CapJoinMode::Chained` contiguous run grouping (broken by `FlexSpacer`, `EditGhost`, or explicit `separator` widgets), alternating `surface`/`surface_alt` per capsule in each run, inner separator/cap suppression, single boundary transition runs owned by the left widget's `WidgetHitSpan`, thin-divider fallback when `left_bg == right_bg`, directional color inversion for left-pointing boundary solids, and Nerd Font Off PUA-free degradation.
- Extend `apply_center_mode_caps` to handle whole chained runs on the right half (swapping/mirroring outer run caps and reflecting internal chained transitions under `CenterMode::Mirror`) while preserving `MergeMode` outer capsules, `edit_mode` ghost/flex isolation, Stage 2/3 `display_width <= max_width` bounds, and monotonic `WidgetHitSpan` ranges.

**Non-Goals:**
- Curated Cap Shape recipe catalog, refactoring built-in pilled presets off `with_pill_bg()`, or CLI/TUI changes (Waves 2 and 3).

## Decisions

### Decision 1: Two-pass capsule grouping in `normalize_tokens` before style resolution
- **Choice**: Before resolving widget base/span styles in `normalize_tokens()`, scan surviving `content_slots` to identify contiguous merged capsules (`[start_c_idx..=end_c_idx]`) and chained runs (maximal sequences of adjacent real-content capsules with no intervening `FlexSpacer`, `EditGhost`, or explicit `separator` widget when `globals.cap_join == CapJoinMode::Chained`).
  - For each capsule, inspect its outer leading (`first` widget `CapSide::Start`) and outer trailing (`last` widget `CapSide::End`) raw cap symbols to determine `capsule_has_solid_cap` via `contains_solid_cap_glyph`.
  - Compute `capsule_active = is_capsule_mode_active(globals, capsule_has_solid_cap)` and `alt_surface = (cap_join == Chained && run_capsule_idx % 2 == 1)`.
  - Compute `line_capsule_mode = is_capsule_mode_active(globals, any_capsule_has_solid_cap)` and pass it into `SeparatorSlotContext.capsule_mode`.
- **Rationale**: Determining capsule boundaries and solid-cap presence upfront lets every widget in a merged capsule share the exact same `capsule_active` and `alt_surface` flags, lets `StandardSeparatorRenderer` know line-level `capsule_mode` cleanly, and keeps legacy non-capped layouts 100% untouched.

### Decision 2: Owned chained boundary transitions on the left segment's `NormalizedContent`
- **Choice**: Add `chained_boundary: Option<ResolvedCap>`, `chained_boundary_raw: Option<String>`, and `chained_right_bg: Option<ColorSpec>` (or resolve helper `resolve_chained_boundary(raw_glyph, left_style, right_bg, globals, mirror_glyphs, nerd_font)`) on the trailing `NormalizedContent` of each non-final capsule in a chained run:
  - Suppress the inter-capsule `SeparatorRenderer` call and suppress both `left.trailing_cap` and `right.leading_cap` at chained boundaries.
  - Pick raw boundary glyph: `left.raw_end_cap` -> `right.raw_start_cap` -> `"\u{e0b0}"`.
  - Style rule (evaluated after optional `mirror_cap_str` when `mirror_glyphs == true`):
    - If `left_bg != right_bg`:
      - Under Nerd Font On (or non-PUA solid): if `is_inward_cutout_cap(&oriented, CapSide::End)` (left-pointing solid, e.g. `U+E0B2`, `U+E0B6`, `U+E0BA`, `U+E0BE`, `▐`, `◥`, `◢`), emit `fg = right_bg, bg = left_bg`; otherwise emit `fg = left_bg, bg = right_bg` (`bold: false, dim: false`).
      - Under Nerd Font Off: if `oriented` contains a solid PUA glyph, emit `None` (clean adjacent color blocks, zero BMP PUA); non-PUA glyphs degrade via `degrade_cap_for_nerd_font_off`.
    - If `left_bg == right_bg`:
      - Choose thin divider `thin_divider_for_solid_cap(&oriented)` (degraded via `degrade_separator_for_nerd_font_off` when `!nerd_font`, falling back to `"│"` if empty) styled with `fg = palette.separator.or(palette.muted).or(left_style.fg)` on `bg = left_bg` (`bold: false, dim: false`).
  - Emit the boundary run immediately after the left widget's trailing padding with `widget_index: Some(left.widget_index)` so `left`'s `WidgetHitSpan` owns the transition cell and adjacent hit spans remain contiguous and monotonic.
  - In Stage 3 `truncate_overflowing_line`, stripping caps also clears `chained_boundary` and `chained_boundary_width` so `display_width <= max_width` always holds.
- **Rationale**: Including `chained_boundary_width` directly in `NormalizedContent::total_width()` makes Stage 2 priority hiding, flex-spacer distribution, Stage 3 truncation, and `WidgetHitSpan` reconciliation automatically exact without special-case width math.

### Decision 3: Chained-run-aware `apply_center_mode_caps`
- **Choice**: In `apply_center_mode_caps`:
  - When `cap_join == Standalone`, continue grouping merged capsules and resolve swapped caps with `resolve_cap_for_slot_on_side(..., CapSide::Start/End, ...)`.
  - When `cap_join == Chained`, treat each contiguous chained run as one midpoint-tested unit `(run_first_idx, run_last_idx, start_col, end_col)`: if its center falls on the right half (`>= max_width / 2`, or after `last_flex_item_idx` when unbounded), swap outer caps between `run_first_idx` (leading) and `run_last_idx` (trailing) using `resolve_cap_for_slot_on_side`, AND re-resolve every internal `chained_boundary` in the run with `mirror_glyphs = (center_mode == Mirror)`.
- **Rationale**: A chained Powerline bar on the right half of a `flex_spacer` should visually reverse as one coherent chevron strip (` A  B`) under `center_mode: mirror`, with zero internal cap-splitting or mismatched arrow directions.

## Risks / Trade-offs

- **Existing `tests/render_multiline_layout.rs` snapshots or assertions that set `start_cap`/`end_cap` with solid PUA glyphs without `instance.bg`** → Mitigation: Check all existing tests in `tests/render_multiline_layout.rs`, `tests/render_engine_integration.rs`, and `src/render/layout.rs`; any test specifically asserting transparent solid caps (without `capsule_fill: off`) should be audited carefully against the Wave 1 spec (which intentionally makes `capsule_fill: auto` fill solid-capped elements by default!).
- **Stage 2 hiding drops a widget mid-chained-run** → Mitigation: Stage 2 re-runs `normalize_tokens()` after each hidden widget, which automatically recomputes chained runs, alternating `surface`/`surface_alt` indices, and boundary transitions cleanly!
