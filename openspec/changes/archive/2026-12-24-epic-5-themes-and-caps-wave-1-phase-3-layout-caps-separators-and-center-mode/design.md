# Design

## Context

Phase 3 completes Wave 1 (`epic-5-themes-and-caps-wave-1-caps-and-center-mode`) by wiring Phase 1's schema (`CenterMode`, global/per-widget cap & separator fields) and Phase 2's pure helpers (`src/render/caps.rs`) into `src/render/pipeline.rs` (`SeparatorSlotContext`, `StandardSeparatorRenderer`) and `src/render/layout.rs` (outer-capsule merged-group wrapping, width budgeting, Stage 2/3 overflow, viewport-midpoint `center_mode`, and `WidgetHitSpan` coverage).

## Goals / Non-Goals

**Goals:**
- Wire `nerd_font: bool` into `SeparatorSlotContext` and update `StandardSeparatorRenderer` to resolve: explicit `separator` widget -> `left_instance.separator` (`Some("")` suppresses) -> `globals.default_separator`, applying `sanitize_symbol` and `degrade_separator_for_nerd_font_off` when `!ctx.nerd_font`.
- Wrap each contiguous merged widget group (`merged_with_prev == true` chain) in `src/render/layout.rs` as one outer capsule: leading cap on first widget, trailing cap on last widget, zero caps at merged interior boundaries.
- Include cap display widths in `content_and_sep_width` (so flex distribution and Stage 2 priority dropping account for caps accurately), strip caps alongside padding in Stage 3 if `target_total <= pad_total + cap_total`, and tag cap `StyledRun`s with their edge widget's `widget_index` so `WidgetHitSpan` and `hit_test` include caps.
- Apply `CenterMode::Literal` / `CenterMode::Mirror` during `materialize_line` by computing each capsule's rendered `[start_col, end_col)` against `max_width / 2` (or last `FlexSpacer` when unbounded) and resolving the swapped leading/trailing caps via `resolve_cap_for_slot`.

**Non-Goals:**
- Changing existing presets' default rendering when caps are `None` and `center_mode` is `Off` (note: check existing tests for `powerline`/`nerd-font` preset separator `\u{e0b1}` when `nerd_font == false` — verify whether any existing test asserts raw `\u{e0b1}` under `nerd_font == false` and keep behavior consistent with Wave 1 spec D-004!).

## Decisions

1. **Capsule cap tracking on `NormalizedContent`:**
   - Each `NormalizedContent` knows whether it is the start of a capsule (`!merged_with_prev`) and the end of a capsule (`!next_is_merged_into_this`).
   - Store resolved left/right raw cap intent (`raw_start_cap: Option<String>`, `start_cap_fg: Option<ColorSpec>` on capsule-leading widgets; `raw_end_cap: Option<String>`, `end_cap_fg: Option<ColorSpec>` on capsule-trailing widgets) plus pre-computed default `ResolvedCap` widths for `content_and_sep_width` budgeting.
   - Because `width(S) + width(body) + width(E) == width(E) + width(body) + width(S)` (and all mirrored pairs in `mirror_cap_str` are 1-to-1 equal width), pre-computing cap widths in `normalize_tokens` gives exact column positions before `materialize_line`!
   - Edge case: what if a merged capsule has `first.base_style.bg != last.base_style.bg` and `nerd_font == false` causes a solid PUA cap to degrade to 1-cell space on one side and `""` on the other? Resolve swapped right-side caps cleanly in `materialize_line` using the edge widget's `base_style`, and if swapping on a heterogeneous-bg merged capsule under `nerd_font == false` ever changes a cap width, `reconcile_runs()` keeps `styled_runs`, `display_width`, `plain`, and `widget_spans` 100% consistent!
2. **Stage 3 narrow-terminal truncation with caps:**
   - For a `NormalizedContent` with caps (`leading_cap_w`, `trailing_cap_w`), `current_total = leading_cap_w + padding.total() + content_width + trailing_cap_w`.
   - When `target_total <= leading_cap_w + padding.total() + trailing_cap_w`, strip caps and padding first (leaving `content_budget = target_total`), then truncate spans on grapheme boundaries so `display_width <= max_width` holds even down to `max_width = 1`.
3. **Explicit `separator` widget under `nerd_font == false`:**
   - `StandardSeparatorRenderer` applies `degrade_separator_for_nerd_font_off` to explicit `separator` widget text, `left_instance.separator`, and `globals.default_separator` whenever `!ctx.nerd_font`, guaranteeing zero `U+E000..=U+F8FF` separator leakage.
4. **Center-mode midpoint classification:**
   - Walk `norm.items` tracking `cursor_col` using exact flex widths (`base_flex` / `flex_remainder` in `Bounded(max_width)`, `1` in `Unbounded`, `0` in `Collapsed`) to determine each capsule's `[capsule_start, capsule_end)`.
   - Bounded (`FlexMode::Bounded(max_width)` or `FlexMode::Collapsed` with known `max_width` — pass `midpoint_width: Option<usize>` into `materialize_line`!): `is_right = (capsule_start + capsule_width / 2) >= max_width / 2`.
   - Unbounded (`midpoint_width == None`): let `last_flex_item_idx = norm.items.iter().rposition(|i| matches!(i, NormalizedItem::FlexSpacer))`; `is_right = last_flex_item_idx.is_some_and(|fi| capsule_first_item_idx > fi)`.
   - When `is_right` and `center_mode != CenterMode::Off`:
     - Capsule leading slot takes the capsule's trailing widget's `end_cap` symbol & `end_cap_fg`, styled against the capsule's leading widget's `base_style`, with `mirror_glyphs = (center_mode == CenterMode::Mirror)`.
     - Capsule trailing slot takes the capsule's leading widget's `start_cap` symbol & `start_cap_fg`, styled against the capsule's trailing widget's `base_style`, with `mirror_glyphs = (center_mode == CenterMode::Mirror)`.

## Risks / Trade-offs

- **Existing tests expecting raw `\u{e0b1}` separator with `RenderOptions::default()` (`nerd_font == false`) → Mitigation:** Inspect any failing existing tests after wiring `degrade_separator_for_nerd_font_off` in `StandardSeparatorRenderer`; update only tests that previously asserted raw PUA under `nerd_font == false` (or pass `.with_nerd_font(true)` when testing Nerd Font preset glyphs) so zero-PUA Nerd Font Off parity is consistently enforced.
