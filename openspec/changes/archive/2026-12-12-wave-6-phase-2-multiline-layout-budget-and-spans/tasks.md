# Tasks

## 1. Render Pipeline IR and v2 Extension Seams

- [x] 1.1 Implement `src/render/pipeline.rs` defining `RenderOptions` (`terminal_width_override`, `color_level_override`, `color_env`, `home_dir`, `columns_env`, pure `Default`, `from_env()`, and effective width/color resolution), structured IR types (`RenderedStatusLine`, `RenderedLine`, `StyledRun`, `WidgetHitSpan`, `hit_test(line_index, col)`, `to_ansi_string()`, `to_plain_string()`, and run-to-ANSI/span reconciliation), and minimal v2 extension traits (`RenderPostProcessor` with `NoopPostProcessor`, `SeparatorSlotContext`, `ResolvedSeparator`, and `SeparatorRenderer` with `StandardSeparatorRenderer`), along with unit tests; verify with `cargo test render::pipeline`

## 2. Multi-Line Layout, Merge Pruning, and Width Budgeting

- [x] 2.1 Implement per-line widget evaluation and token normalization in `src/render/layout.rs` using `WidgetRegistry` with `MergeTargetHidden` chaining, default and explicit `separator` insertion via `SeparatorRenderer`, leading/trailing/duplicate/flex-adjacent orphan-separator pruning, `EffectivePadding` with `Merge`/`MergeNoPadding` inner boundary stripping, and `inherit_colors` progression, along with unit tests; verify with `cargo test render::layout`
- [x] 2.2 Implement `terminal_width` resolution, `flex_spacer` expansion (and unbounded single-space fallback), deterministic overflow cascade (flex collapse to `0`, descending `priority` / right-to-left widget hiding with orphan separator & `MergeTargetHidden` cascade keeping at least one surviving widget, and style-preserving grapheme-boundary `...` / `< 4` hard-clip truncation recording `truncated: true`), monotonic `StyledRun`/`WidgetHitSpan` column tracking, `RenderPostProcessor` invocation, and final ANSI + OSC 8 serialization in `src/render/layout.rs`, along with unit tests; verify with `cargo test render::layout`

## 3. Module Exports and Multi-Line Integration Verification

- [x] 3.1 Expose `pub mod layout;` and `pub mod pipeline;` with clean re-exports in `src/render/mod.rs` and add integration tests in `tests/render_multiline_layout.rs` covering multi-line layout, flex right-alignment, narrow-terminal overflow cascades, merge and orphan-separator pruning, `(line_index, col)` hit-testing across widgets/padding/separators/flex gaps, OSC 8 zero-width invariance, and custom `RenderPostProcessor` and `SeparatorRenderer` injection; verify with `cargo test --test render_multiline_layout`
- [x] 3.2 Run full workspace quality gates (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `openspec validate wave-6-phase-2-multiline-layout-budget-and-spans --strict`, and `decisions.py validate --change wave-6-phase-2-multiline-layout-budget-and-spans --strict`) and confirm all checks pass with zero warnings

## Workflow follow-up

- Complete independent Step 2 verification, sync `render-multiline-layout-and-spans` to main specs, archive `wave-6-phase-2-multiline-layout-budget-and-spans`, sync decisions, and mark task `2.2` done in `openspec/changes/wave-6-layout-and-rendering-engine/tasks.md`.
