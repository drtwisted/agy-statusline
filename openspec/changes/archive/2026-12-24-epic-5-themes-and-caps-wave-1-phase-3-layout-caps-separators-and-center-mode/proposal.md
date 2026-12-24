# Proposal

## Why

With the schema (Phase 1) and pure cap styling/mirror/PUA-degradation helpers (Phase 2) in place, the multi-line layout engine and `StandardSeparatorRenderer` must emit outer-capsule caps, honor trailing per-widget separator overrides, resolve viewport-midpoint `CenterMode::Literal`/`Mirror` orientation, and enforce strict overflow width budgeting and hit-span invariants end-to-end.

## What Changes

- Update `SeparatorSlotContext` and `StandardSeparatorRenderer` in `src/render/pipeline.rs` to carry `nerd_font: bool`, apply trailing `left_instance.separator` overrides (below explicit `separator` widgets and above `globals.default_separator`, with `Some("")` suppressing emission), and apply Nerd Font Off PUA degradation when `nerd_font == false`.
- Update `src/render/layout.rs` to:
  - Group contiguous merged widgets (`MergeMode::Merge` / `MergeNoPadding`) into single outer capsules (`first` widget's `start_cap` on left, `last` widget's `end_cap` on right, zero inner caps at merged boundaries).
  - Account for cap widths in `content_and_sep_width`, flex expansion, Stage 2 priority dropping, and Stage 3 narrow-terminal truncation (stripping caps alongside padding when ultra-narrow budgets require it).
  - Emit cap `StyledRun`s tagged with their owning widget's `widget_index` so `WidgetHitSpan` and `RenderedLine::hit_test` cover each widget's caps seamlessly.
  - Resolve `CenterMode::Literal` and `CenterMode::Mirror` per capsule against the rendered viewport midpoint (`capsule_center >= max_width / 2`) or `flex_spacer` fallback when unbounded, preserving monotonic `[start_col, end_col)` bounds without oscillation.
- Add unit and integration tests in `src/render/layout.rs`, `src/render/pipeline.rs`, and `tests/` verifying merged outer capsules, trailing separator overrides, `Literal` vs `Mirror` center-mode across odd/even/unbounded widths, Stage 2/3 truncation, `hit_test`, CLI `preview`, and zero-PUA Nerd Font Off parity.

## Capabilities

### New Capabilities

### Modified Capabilities
- `element-caps-and-center-mode`: Outer-capsule merged-group cap layout, trailing per-widget separator override, and viewport-midpoint `center_mode` integration.
- `render-multiline-layout-and-spans`: Emit cap runs inside `WidgetHitSpan`, honor per-widget trailing separator overrides, enforce overflow width budgeting with caps, and apply `center_mode` cap orientation.

## Impact

- Parent wave: `openspec/changes/epic-5-themes-and-caps-wave-1-caps-and-center-mode/`
- Depends on: `epic-5-themes-and-caps-wave-1-phase-1-caps-and-center-mode-schema`, `epic-5-themes-and-caps-wave-1-phase-2-cap-styling-and-nerd-font-fallback`
- Consumed by: Wave 2 (`epic-5-themes-and-caps-wave-2-pickers-and-preview-ux`), Wave 3 (`epic-5-themes-and-caps-wave-3-theme-sharing-and-pills`)
- Target files: `src/render/layout.rs`, `src/render/pipeline.rs`, `tests/`.
- Verification: `cargo test`, `cargo clippy --all-targets -- -D warnings`.
