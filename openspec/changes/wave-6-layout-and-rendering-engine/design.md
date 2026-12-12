# Design

## Context

See `proposal.md` for motivation and scope. Wave 1 established the Rust 2024 crate (`unsafe_code = "deny"`, `unicode-segmentation = "1"`, `unicode-width = "0.2"`, `ratatui = "0.29"`), Wave 2 defined the `schemaVersion: 1` configuration types (`Config`, `LineConfig`, `TitleConfig`, `GlobalConfig`, `WidgetInstance`, `ColorSpec`, `ColorLevel`, `PaddingSpec`, `MergeMode`, `HideCondition`, and `extra` maps for v2 `gradient`/`powerline`), Wave 3 provided `RenderContext` with `StdinPayload.terminal_width`, and Wave 5 completed the 33-widget built-in catalog returning escape-free structured `WidgetOutput` (`Hidden | FlexSpacer | Visible(RenderedSegment)` with `OutputSpan` roles, style hints, and sanitized `hyperlink` URLs) plus shared `E6` number formatting in `src/widgets/format.rs`.

Wave 6 implements `src/render/` as a pure, I/O-free, zero-new-dependency layout and rendering core consumed directly by Wave 7 (piped `statusLine` and `--title` CLI output) and Wave 8 (interactive Ratatui workbench TUI live previews and mouse hit-testing).

## Goals / Non-Goals

**Goals:**
- Render unlimited independent status lines to ANSI + OSC 8 strings while strictly enforcing `terminal_width` bounds across narrow (40-col) and wide (160+-col) terminals.
- Share one escape-free grapheme display-width and ANSI-stripping implementation across production layout and test verification.
- Provide a structured `RenderedStatusLine` intermediate representation (IR) with `StyledRun` and `WidgetHitSpan` + `hit_test(line_index, col)` so Wave 8 renders the live bottom bar into Ratatui with zero ANSI re-parsing and exact mouse selection.
- Provide a clean single-line plain-text `--title` renderer (`E10`) guaranteed free of ANSI/OSC sequences and control characters.
- Expose minimal v2 extension hooks (`RenderPostProcessor` and `SeparatorRenderer`) so Gradients (`E4`) and Powerline (`E8`) layer cleanly without rewriting core layout math.

**Non-Goals:**
- Implementing v2 Gradients (`E4`) or Powerline (`E8`) rendering logic in v1 (only their clean extension seams are built here).
- Re-implementing `E6` numeric formatting (already delivered and tested in `src/widgets/format.rs` during Wave 5).
- Performing CLI argument parsing, `stdin` reading, or terminal TTY event loops (owned by Waves 7 and 8).
- Adding new Cargo dependencies.

## Architecture

```text
  Config + RenderContext + WidgetRegistry + RenderOptions
                            |
                            v
  +----------------------------------------------------------+
  | Stage 1: Evaluate, Merge & Style Resolution              |
  |  - Evaluate widgets in line order via WidgetRegistry     |
  |  - Propagate MergeTargetHidden to dependent widgets      |
  |  - Resolve fg/bg/bold/dim/dim_parens/inherit_colors      |
  |  - Group Merge / MergeNoPadding adjacent chains          |
  +----------------------------+-----------------------------+
                               |
                               v
  +----------------------------------------------------------+
  | Stage 2: Line Layout, Flex & Width Budget Solver         |
  |  - Insert default/explicit separators; prune orphans     |
  |  - Apply PaddingSpec (omitting inner pad on no-pad merge)|
  |  - Measure escape-free grapheme cell widths              |
  |  - Resolve terminal_width: override -> stdin -> COLUMNS  |
  |  - Expand flex_spacers OR run overflow cascade:          |
  |      1. Collapse flex spacers to 0                       |
  |      2. Hide lowest-priority widgets (default 128, R->L) |
  |      3. Truncate widest surviving widget(s) with "..."   |
  |  - Compute monotonic StyledRun & WidgetHitSpan columns   |
  +----------------------------+-----------------------------+
                               |
                               v
  +----------------------------------------------------------+
  | Stage 3: Post-Layout Hook (v2 Seam)                      |
  |  - RenderPostProcessor::process(&mut RenderedStatusLine) |
  |  - No-op in v1; v2 Gradients (E4) & Powerline (E8) hook  |
  +----------------------------+-----------------------------+
                               |
               +---------------+---------------+
               v                               v
  +-------------------------+     +--------------------------+
  | Stage 4a: ANSI + OSC 8  |     | Stage 4b: Structured IR  |
  |  - ColorLevel downsample|     |  - Vec<StyledRun>        |
  |  - SGR + ST OSC 8 emit  |     |  - Vec<WidgetHitSpan>    |
  |  - stdout (Wave 7)      |     |  - hit_test(line, col)   |
  +-------------------------+     |  - Ratatui TUI (Wave 8)  |
                                  +--------------------------+
```

## Decisions

### Decision 1: Escape-Free Grapheme Width Measurement & ST-Terminated OSC 8 (`D-001`)
- **Choice:** Implement `src/render/width.rs` using `unicode-segmentation` and `unicode-width` (`0.2`) directly over escape-free `OutputSpan.text`. Compute cell width per extended grapheme cluster: treat multi-codepoint emoji/ZWJ/VS16 clusters as 2 cells, Private Use Area Nerd Font glyphs (`\u{e000}..=\u{f8ff}`, supplementary PUA) as 1 cell, combining marks and control characters as 0 cells. Emit OSC 8 hyperlinks with the `ST` terminator (`\x1b]8;;<url>\x1b\\...text...\x1b]8;;\x1b\\`) so hyperlinks contribute 0 measured cells by construction. Provide `strip_ansi` and grapheme-safe `truncate_to_width` in the same module.
- **Rationale:** Measuring escape-free spans eliminates ANSI/OSC parsing bugs during layout, guarantees exact alignment of right-aligned flex spacers and TUI hit spans even with Nerd Font icons and compound emoji, and aligns production width measurement with `tests/harness/mod.rs` using zero new dependencies.
- **Alternatives Considered:** Calling raw `UnicodeWidthStr::width` directly without per-grapheme ZWJ/emoji normalization. Rejected because compound ZWJ emoji can be over-counted, causing premature truncation and shifted TUI click spans.

### Decision 2: Deterministic Line Overflow Cascade (`D-002`)
- **Choice:** Resolve effective line width in precedence order: `RenderOptions.terminal_width_override` -> `RenderContext.payload.terminal_width` -> `COLUMNS` environment variable (via injected/optional env reader) -> `None` (unbounded, where active `flex_spacer`s collapse to a single space `' '`). When a line exceeds the effective `terminal_width`:
  1. Collapse all `flex_spacer`s to `0` cells (inserting no extra gap; adjacent widgets retain their normal separator/padding unless merged).
  2. Hide lowest-priority widgets one by one—highest `WidgetInstance.priority` numeric value drops first (defaulting to `128` when `None`, so explicit `0..127` survive longer and `129..255` drop earlier; tie-breaking right-to-left to preserve left-anchored status/cwd). After each hide, prune orphaned separators and any dependent widgets whose `MergeTargetHidden` rule triggers, while always preserving at least the single highest-priority visible widget.
  3. If the surviving widget(s) still exceed `terminal_width`, gracefully truncate the widest surviving widget(s) on grapheme boundaries with ASCII `...` (or hard-clip to exact budget when remaining budget `< 4` cells), marking `WidgetHitSpan.truncated = true`.
- **Rationale:** Directly honors Wave 2's `WidgetInstance.priority` specification (used in `builtin_compact`), avoids leaving dangling pipes or empty brackets, and guarantees strict `<= terminal_width` compliance down to ultra-narrow terminals (40 cols and below).
- **Alternatives Considered:** Truncating wide widgets to a minimum width *before* hiding lower-priority widgets. Rejected because low-priority clutter (like secondary telemetry) would force critical widgets like `cwd` to shrink prematurely on 60–80 column terminals.

### Decision 3: Structured `RenderedStatusLine` IR with `StyledRun`s and `WidgetHitSpan`s (`D-003`)
- **Choice:** Have the status line engine return `RenderedStatusLine { lines: Vec<RenderedLine> }`, where each `RenderedLine` exposes:
  - `line_index: usize`
  - `ansi: String` (ready for piped `stdout`)
  - `plain: String` (escape-free visible text)
  - `display_width: usize`
  - `styled_runs: Vec<StyledRun>` (`text`, resolved `fg`, `bg`, `bold`, `dim`, `hyperlink`, `widget_index: Option<usize>`, half-open `[start_col, end_col)`)
  - `widget_spans: Vec<WidgetHitSpan>` (`line_index`, `widget_index`, `widget_id: Option<String>`, `widget_type: String`, `start_col: usize`, `end_col: usize` inclusive of widget padding, `truncated: bool`, `merged_with_prev: bool`)
  - Helper `RenderedStatusLine::hit_test(&self, line_index: usize, col: usize) -> Option<&WidgetHitSpan>`.
- **Rationale:** Wave 7 emits `rendered.to_ansi_string()` directly with zero extra work, while Wave 8 converts `styled_runs` directly into Ratatui `Span`s with zero ANSI re-parsing and uses `hit_test(line, col)` for exact mouse click/hover selection on the bottom bar.
- **Alternatives Considered:** Returning only ANSI strings plus raw `(widget_index, start_col, end_col)` tuples. Rejected because Wave 8 would have to re-parse ANSI SGR codes back into Ratatui styles, risking visual drift.

### Decision 4: Style Cascade, Color Downsampling, and Merge Semantics
- **Choice:**
  - **ColorLevel resolution:** `ColorLevel::Auto` inspects `NO_COLOR` (`None`), `COLORTERM=truecolor|24bit` (`Truecolor`), `TERM` containing `256color` (`Ansi256`), or falls back to `Basic16` (pure helper taking env/override inputs so tests stay 100% deterministic without mutating global process env). `Truecolor` -> `Ansi256` maps RGB to the nearest entry in the 6x6x6 xterm color cube / 24-step grayscale ramp; `Ansi256` / `Truecolor` -> `Basic16` maps to the nearest standard 16 ANSI color by Euclidean RGB distance.
  - **Style precedence (per `OutputSpan`):** explicit `WidgetInstance` override (`fg`/`bg`/`bold`/`dim`) -> inherited neighbor color (when `globals.inherit_colors` is true and a prior visible widget established a color) -> `OutputSpan` hint (`fg_hint`/`bold_hint`/`dim_hint`) -> `GlobalConfig` default (`fg`/`bg`/`global_bold`). When `instance.dim_parens == Some(true)` (or default behavior when explicitly enabled), `SpanRole::Paren` sets `dim = true`. `SpanRole::Muted` defaults to `dim = true` unless `instance.dim == Some(false)` (preserving `high-contrast` preset's no-dim contract).
  - **Merge semantics:** A widget with `merge: Merge | MergeNoPadding` attaches to the immediately preceding non-hidden, non-separator, non-flex widget on the same line: no separator is inserted between them; `Merge` retains inner padding while `MergeNoPadding` strips trailing padding of the predecessor and leading padding of the merging widget. If the predecessor evaluated to `Hidden`, `RenderEvalOptions.merge_target_hidden` is passed as `true` to the merging widget (chaining transitively if multiple widgets merge in sequence).
- **Rationale:** Every field defined in Wave 2 (`GlobalConfig`, `WidgetInstance`) and every preset contract (`high-contrast` setting `dim: Some(false)`, `compact` setting `default_padding: 0`, `minimal` setting `minimalist: true`) behaves predictably and deterministically.
- **Alternatives Considered:** Treating `globals.fg`/`bg` as a hard override over widget-specific colors. Rejected because `builtin_high_contrast()` sets both `globals.fg = BrightWhite` and per-widget `fg = BrightCyan`/`BrightGreen`/`BrightYellow` expecting per-widget colors to win while globals style uncolored widgets and separators.

### Decision 5: Minimal v2 Extension Seams (`RenderPostProcessor` & `SeparatorRenderer`) (`D-004`)
- **Choice:** Define two minimal traits in `src/render/pipeline.rs`:
  - `RenderPostProcessor: Send + Sync`: `fn process(&self, config: &Config, lines: &mut [RenderedLine])` invoked after layout/budgeting and before ANSI serialization (default: `NoopPostProcessor`). Gives v2 Gradients (`E4`) per-cell RGB interpolation across `StyledRun`s and v2 Powerline (`E8`) cross-line column auto-alignment and transition recoloring.
  - `SeparatorRenderer: Send + Sync`: resolves the separator text and style between two adjacent laid-out widget slots (default: `StandardSeparatorRenderer` emitting `globals.default_separator` or explicit `separator` widget). Gives v2 Powerline (`E8`) clean arrow/rounded glyph and fg/bg bridging injection.
- **Rationale:** Zero runtime overhead in v1, no speculative dead code, and clean architectural boundaries aligned with Wave 2's lossless `extra` JSON slots.
- **Alternatives Considered:** Hardcoding v1 formatting into one monolithic render function and refactoring in v2. Rejected because Powerline background continuity and cross-line alignment would require invasive rewrites later.

### Decision 6: Atomic 3-Phase Decomposition (`D-005`)
- **Choice:** Decompose Wave 6 into 3 sequential, independently testable phases:
  1. `wave-6-phase-1-width-color-and-style-pipeline` — `src/render/width.rs`, `src/render/color.rs`, `src/render/style.rs` (grapheme width, ANSI strip, grapheme-safe `...` truncation, `ColorLevel` detection & downsampling, SGR/OSC 8 serializer, style cascade, `dim_parens`, `inherit_colors`, merge-chain metadata).
  2. `wave-6-phase-2-multiline-layout-budget-and-spans` — `src/render/layout.rs`, `src/render/pipeline.rs` (multi-line widget evaluation with `MergeTargetHidden`, separator/orphan pruning, flex spacer expansion, `terminal_width` overflow cascade, `RenderedStatusLine`/`RenderedLine`/`StyledRun`/`WidgetHitSpan` + `hit_test`, v2 `RenderPostProcessor` and `SeparatorRenderer` hooks).
  3. `wave-6-phase-3-title-renderer-and-golden-verification` — `src/render/title.rs`, unified `RenderEngine` facade in `src/render/mod.rs`, and full integration & golden-snapshot verification across all 6 presets, 5 `MockScenario` states, and 11 Wave 1 fixtures (narrow 40-col, wide 160-col, emoji/Nerd Font, OSC 8 hyperlinks, `--title` purity, and TUI hit-testing).
- **Rationale:** Separates low-level primitives (Phase 1), multi-line spatial layout & IR (Phase 2), and `--title` + end-to-end verification (Phase 3) into crisp, small review units.
- **Alternatives Considered:** Merging Phases 1 & 2 into a single large phase (harder to audit), or splitting into 4 phases (unnecessary overhead for closely coupled color/style modules).

## Risks / Trade-offs

- **Terminal-specific emoji/Nerd Font width disagreements** -> Mitigated by normalizing grapheme clusters deterministically in `src/render/width.rs` (ZWJ/VS16 emoji = 2, PUA Nerd Font = 1) and keeping the first 5 built-in presets ASCII-safe while explicitly testing Nerd Font and emoji edge cases.
- **Overflow cascading interacting with merged chains and `MergeTargetHidden`** -> Mitigated by treating merged chains and `MergeTargetHidden` dependents consistently during priority hiding and running an explicit orphan-separator pruning pass after every hide step.
- **Post-processor mutations invalidating `display_width` or `ansi`** -> Mitigated by serializing `ansi` and `plain` *after* `RenderPostProcessor::process` completes, and documenting width-preservation invariants on `RenderPostProcessor` (or recomputing `display_width`/`end_col` if a v2 processor pads columns for Powerline alignment).
- **Cold-start latency overhead from excessive allocations** -> Mitigated by avoiding regex crates entirely, pre-sizing string buffers, and keeping `RenderEngine` purely stack/slice-driven with zero filesystem or subprocess I/O.
