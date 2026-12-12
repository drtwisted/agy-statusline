# Proposal

## Why

Multi-line status bars must evaluate widgets with `MergeTargetHidden` propagation, prune orphaned separators, expand flex spacers to fill wide terminals, gracefully degrade on narrow terminals via deterministic priority hiding and truncation, and expose hit-testable span coordinates and v2 extension hooks for Waves 7 and 8.

## What Changes

- Implement `src/render/pipeline.rs`:
  - Structured IR types: `RenderedStatusLine`, `RenderedLine`, `StyledRun`, `WidgetHitSpan`, `RenderOptions` (explicit `terminal_width_override`, `color_level_override`, `home_dir`, optional `columns_env`), and `RenderedStatusLine::hit_test(line_index, col)` / `to_ansi_string()`.
  - Minimal v2 extension traits: `RenderPostProcessor` (`NoopPostProcessor` default) with cross-line mutable access to laid-out `RenderedLine`s (seam for v2 Gradients `E4` and Powerline `E8` column alignment) and `SeparatorRenderer` (`StandardSeparatorRenderer` default).
- Implement `src/render/layout.rs`:
  - Per-line widget evaluation via `WidgetRegistry`, passing `RenderEvalOptions::merge_target_hidden` through adjacent `Merge`/`MergeNoPadding` chains.
  - Default and explicit (`separator` widget) separator insertion with leading, trailing, and duplicate orphan-separator pruning.
  - Padding application respecting `globals.default_padding` and `MergeNoPadding` inner boundary stripping.
  - `terminal_width` resolution (`RenderOptions.terminal_width_override` -> `stdin.terminal_width` -> `COLUMNS` env -> unbounded) and `flex_spacer` expansion (collapsing to 1 space when unbounded).
  - Deterministic overflow cascade: (1) collapse flex spacers to `0`, (2) hide lowest-priority widgets one by one (highest `priority: u8` first, default `128`, tie-break right-to-left) with orphan separator & `MergeTargetHidden` pruning while keeping at least the highest-priority widget, (3) truncate widest surviving widget(s) on grapheme boundaries with `...` (hard-clip if budget `< 4`), recording `truncated: true`.
  - Monotonic `[start_col, end_col)` column tracking for `StyledRun` and `WidgetHitSpan`, post-processor invocation, and final ANSI + OSC 8 serialization.
- Add unit and integration tests in `tests/render_multiline_layout.rs` covering multi-line layout, flex alignment, narrow-terminal overflow cascades, merge/orphan pruning, mouse hit-testing, and custom `RenderPostProcessor` injection.

## Capabilities

### New Capabilities
- `render-multiline-layout-and-spans`: Multi-line widget evaluation, separator/merge resolution, flex spacer expansion, priority/truncation width budgeting, structured hit-testable `RenderedStatusLine` IR, and v2 post-layout pipeline hooks.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-6-layout-and-rendering-engine/`.
- Depends on: `wave-6-phase-1-width-color-and-style-pipeline`.
- Consumed by: `wave-6-phase-3-title-renderer-and-golden-verification`, Wave 7 (piped `statusLine`), and Wave 8 (Ratatui live bottom bar + mouse hit-testing).
