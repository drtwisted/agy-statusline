# Design

## Context

See `proposal.md` for motivation and scope, and `openspec/changes/wave-6-layout-and-rendering-engine/design.md` (Decisions `D-002`, `D-003`, `D-004`, `D-005`) for the parent wave architecture. Phase 1 (`wave-6-phase-1-width-color-and-style-pipeline`) delivered the pure primitive layer in `src/render/width.rs` (`display_width_plain`, `grapheme_width`, `strip_ansi`, `truncate_to_width`), `src/render/color.rs` (`ColorEnv`, `ResolvedColorLevel`, `resolve_color_level`, `format_styled_text`), and `src/render/style.rs` (`ResolvedStyle`, `InheritedColors`, `EffectivePadding`, `resolve_span_style`, `resolve_widget_base_style`, `resolve_separator_style`, `effective_merge_mode`, `suppresses_separator`, `resolve_slot_padding`).

Phase 2 builds the multi-line spatial layout engine and structured render IR (`src/render/pipeline.rs` and `src/render/layout.rs`) directly on top of Phase 1 primitives and Wave 5's `WidgetRegistry` without adding any dependencies or performing terminal/filesystem I/O.

## Goals / Non-Goals

**Goals:**
- Define the structured `RenderedStatusLine`, `RenderedLine`, `StyledRun`, `WidgetHitSpan`, and `RenderOptions` IR in `src/render/pipeline.rs` with zero-reparse Ratatui compatibility and exact `(line_index, col)` mouse hit-testing.
- Expose clean, zero-overhead v2 extension traits (`RenderPostProcessor` + `NoopPostProcessor`, `SeparatorRenderer` + `StandardSeparatorRenderer`) in `src/render/pipeline.rs`.
- Implement pure multi-line evaluation, `MergeTargetHidden` propagation, orphan separator pruning, merge-boundary padding, flex expansion, deterministic overflow cascading, and post-processor-aware ANSI/OSC 8 serialization in `src/render/layout.rs`.
- Re-export the Phase 2 public API cleanly from `src/render/mod.rs` and verify all behaviors via unit tests and `tests/render_multiline_layout.rs`.

**Non-Goals:**
- Implementing `--title` plain-text rendering or the unified `RenderEngine` facade (owned by Wave 6 Phase 3).
- Implementing v2 Gradients (`E4`) or Powerline (`E8`) visual algorithms (only their `RenderPostProcessor` and `SeparatorRenderer` seams are delivered here).
- Reading stdin, spawning subprocesses, or rendering Ratatui frames (owned by Waves 7 and 8).

## Decisions

### Decision 1: Pure, Injectable `RenderOptions` with Explicit `from_env()` Constructor
- **Choice:** `RenderOptions` holds `terminal_width_override: Option<usize>`, `color_level_override: Option<ColorLevel>`, `color_env: Option<ColorEnv>`, `home_dir: Option<String>`, and `columns_env: Option<String>`. `RenderOptions::default()` sets all fields to `None` (never touching process env, so unit/integration tests stay 100% deterministic), while `RenderOptions::from_env()` snapshots `ColorEnv::from_env()`, `COLUMNS`, and `HOME` for production CLI callers. Width resolution follows `terminal_width_override` -> `ctx.payload.terminal_width` -> parsed positive `columns_env` -> `None` (unbounded).
- **Rationale:** Keeps layout pure and race-free under parallel `cargo test` execution while supporting full Wave 7 CLI environment resolution.
- **Alternatives Considered:** Reading `std::env::var("COLUMNS")` inside `layout_status_line` directly when `columns_env` is `None`. Rejected because developer/CI terminal `COLUMNS` or `NO_COLOR` variables would leak into tests and cause flaky assertions.

### Decision 2: Re-Prune and Re-Measure Token Stream on Every Overflow Drop
- **Choice:** Represent each evaluated line as an ordered sequence of typed tokens (`Content`, `ExplicitSeparator`, `FlexSpacer`) referencing original `widget_index` values. Implement a pure normalization pass over active tokens that prunes leading/trailing/duplicate/flex-adjacent explicit separators, resolves merge boundaries and `EffectivePadding`, computes `InheritedColors` left-to-right across surviving content widgets, and resolves separators via `SeparatorRenderer`. During Stage 2 overflow hiding, mark the lowest-priority widget (highest `priority.unwrap_or(128)`, tie-break right-to-left) hidden, cascade `HideCondition::MergeTargetHidden` dependents (without dropping the last surviving content widget), and re-run the normalization pass.
- **Rationale:** Guarantees orphan separators, `MergeNoPadding` inner boundaries, and `inherit_colors` remain 100% consistent after any combination of initial hides or overflow drops, avoiding fragile incremental patch-up bugs.
- **Alternatives Considered:** Mutating pre-built `StyledRun` vectors in place during overflow hiding. Rejected because removing a widget invalidates neighbor `MergeNoPadding` padding, adjacent separators, and inherited colors.

### Decision 3: Style-Preserving Multi-Span Grapheme Truncation in Stage 3 Overflow
- **Choice:** When a surviving content widget still exceeds the remaining cell budget in Stage 3: first shrink/strip padding only if `max_width <= padding.total()`, then truncate the widget's resolved spans left-to-right on extended grapheme boundaries (`unicode-segmentation` + `grapheme_width`), appending `"..."` in the last kept span's style (with `hyperlink: None`) when content budget `>= 4` cells, or hard-clipping without `...` when `< 4` cells, and setting `truncated = true` on its `WidgetHitSpan`.
- **Rationale:** Preserves per-span colors, bold/dim attributes, and links on the visible prefix of multi-span widgets (such as icon + value) while upholding the exact `display_width <= terminal_width` invariant down to `0` columns.
- **Alternatives Considered:** Flattening all widget spans into a single plain string and calling `truncate_to_width` before styling. Rejected because it would discard per-span color/role styling (e.g., distinct icon and value colors) whenever a widget truncates.

### Decision 4: Serialize `plain`, `ansi`, `display_width`, and Reconcile Spans After `RenderPostProcessor`
- **Choice:** Build initial `StyledRun`s and `WidgetHitSpan`s for all lines, invoke `post_processor.process(config, &mut lines)` across the full `&mut [RenderedLine]` slice, and then finalize each line by re-synchronizing contiguous `[start_col, end_col)` bounds across `styled_runs`, reconciling each `WidgetHitSpan`'s `[start_col, end_col)` from its owned `StyledRun`s (preserving empty truncated spans cleanly), computing `plain` and `display_width`, and emitting `ansi` via Phase 1's `format_styled_text` at the resolved `ResolvedColorLevel`.
- **Rationale:** Ensures both color-only post-processors (v2 Gradients `E4`) and column-padding post-processors (v2 Powerline `E8` cross-line alignment) stay automatically synchronized across `styled_runs`, `widget_spans`, `plain`, `display_width`, and `ansi`.
- **Alternatives Considered:** Serializing `ansi` before `RenderPostProcessor` and requiring processors to manually re-encode SGR codes. Rejected because it duplicates ANSI encoding logic and invites IR/ANSI drift.

## Risks / Trade-offs

- **All-hidden line vs. omitted line** -> Preserving one `RenderedLine` per entry in `config.lines` (with empty strings and `display_width == 0` when all widgets hide) keeps `line_index` 1:1 with `config.lines` for Wave 8 TUI row selection.
- **Zero-width terminal override (`Some(0)`)** -> Handled explicitly as a valid narrow bound where every widget truncates to empty (`width == 0`, `truncated == true`), preventing panics or integer underflow.
- **`MergeTargetHidden` cascade emptying a line** -> Guarding the overflow cascade so `MergeTargetHidden` propagation never drops the sole surviving content widget ensures the spec's "always preserve at least the highest-priority widget" invariant holds even under unusual priority inversions.
