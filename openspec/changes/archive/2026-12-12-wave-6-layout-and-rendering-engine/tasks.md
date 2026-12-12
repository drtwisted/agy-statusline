# Tasks

## 1. Wave 6 Phase Handoff Scaffolding

- [x] 1.1 Scaffold all 3 atomic Wave 6 phase handoff OpenSpec changes (`wave-6-phase-1-width-color-and-style-pipeline`, `wave-6-phase-2-multiline-layout-budget-and-spans`, and `wave-6-phase-3-title-renderer-and-golden-verification`) as proposal-only handoffs and verify they appear in `openspec list --json`

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Complete `wave-6-phase-1-width-color-and-style-pipeline` (implement `src/render/width.rs` grapheme display width, ANSI stripping, and grapheme-safe `...` truncation; `src/render/color.rs` `ColorLevel` detection/downsampling, SGR emission, and ST-terminated OSC 8 hyperlinks; and `src/render/style.rs` widget/global style cascade, `dim_parens`, `inherit_colors`, and merge-chain resolution); verify with `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate wave-6-phase-1-width-color-and-style-pipeline --strict`
- [x] 2.2 Complete `wave-6-phase-2-multiline-layout-budget-and-spans` (`Depends on: wave-6-phase-1-width-color-and-style-pipeline`; implement `src/render/layout.rs` and `src/render/pipeline.rs` multi-line widget evaluation with `MergeTargetHidden` chaining, default/explicit separator and orphan pruning, `flex_spacer` expansion, deterministic `terminal_width` overflow cascade, structured `RenderedStatusLine` IR with `StyledRun`/`WidgetHitSpan`/`hit_test`, and v2 `RenderPostProcessor`/`SeparatorRenderer` extension seams); verify with `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate wave-6-phase-2-multiline-layout-budget-and-spans --strict`
- [x] 2.3 Complete `wave-6-phase-3-title-renderer-and-golden-verification` (`Depends on: wave-6-phase-1-width-color-and-style-pipeline`, `wave-6-phase-2-multiline-layout-budget-and-spans`; implement `src/render/title.rs` single-line plain-text `--title` renderer with ANSI/control stripping and `max_length` truncation, unified `RenderEngine` facade in `src/render/mod.rs`, and full cross-preset/mock/fixture golden, width-compliance, OSC 8, and TUI hit-test integration tests); verify with `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate wave-6-phase-3-title-renderer-and-golden-verification --strict`

## Workflow follow-up

- Execute each generated `wave-6-phase-<P>-<slug>` change sequentially in dependency order via `apply-wave` (Phase 1 -> Phase 2 -> Phase 3).
- Once all 3 phases are checked off, validate `wave-6-layout-and-rendering-engine --strict`, sync `layout-and-rendering-engine` to `openspec/specs/layout-and-rendering-engine/spec.md`, archive `wave-6-layout-and-rendering-engine`, and run `decisions.py sync --change wave-6-layout-and-rendering-engine`.
