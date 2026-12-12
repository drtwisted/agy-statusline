# Proposal

## Why

Accurate terminal rendering depends on shared, escape-free Unicode grapheme width measurement, deterministic `ColorLevel` downsampling and SGR/OSC 8 serialization, and predictable per-widget/global style cascading before multi-line layout budgeting can be assembled reliably.

## What Changes

- Implement `src/render/width.rs`:
  - Extended grapheme cluster display-width measurement (`unicode-segmentation` + `unicode-width`) over escape-free text, normalizing multi-codepoint emoji/ZWJ/VS16 clusters to 2 cells, Private Use Area Nerd Font glyphs to 1 cell, and combining marks/controls to 0 cells.
  - Shared `strip_ansi` parser (CSI, BEL/ST-terminated OSC, DCS/APC/ESC) and grapheme-safe `truncate_to_width` with ASCII `...` (hard-clipping when budget `< 4` cells).
- Implement `src/render/color.rs`:
  - Pure `ColorLevel::Auto` capability resolution (`NO_COLOR`, `COLORTERM`, `TERM`) with explicit override support for deterministic tests.
  - Lossless downsampling (`Truecolor` -> `Ansi256` 6x6x6 cube/grayscale -> `Basic16` nearest ANSI color -> `None`), ANSI SGR sequence emission with clean resets, and ST-terminated OSC 8 hyperlink serialization (`\x1b]8;;<url>\x1b\\...`).
- Implement `src/render/style.rs`:
  - Style resolution types (`ResolvedStyle`, `StyledRun` styling primitives) cascading `WidgetInstance` overrides (`fg`, `bg`, `bold`, `dim`, `dim_parens`) -> `globals.inherit_colors` neighbor propagation -> `OutputSpan` hints & `SpanRole` rules (`Paren`, `Muted`) -> `GlobalConfig` defaults (`fg`, `bg`, `global_bold`).
  - Adjacent merge helpers for `MergeMode` (`Off`, `Merge`, `MergeNoPadding`) and `PaddingSpec` boundary stripping.
- Expose Phase 1 submodules in `src/render/mod.rs` and add comprehensive unit + integration tests in `tests/render_width_color_style.rs`.

## Capabilities

### New Capabilities
- `render-width-color-and-style`: Escape-free grapheme width measurement, ANSI stripping and grapheme-safe truncation, `ColorLevel` detection/downsampling, SGR/OSC 8 emission, and widget/global style cascade and merge helpers.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-6-layout-and-rendering-engine/`.
- Depends on: Waves 1 (`unicode-segmentation`, `unicode-width`), 2 (`ColorSpec`, `ColorLevel`, `PaddingSpec`, `MergeMode`, `GlobalConfig`, `WidgetInstance`), and 5 (`OutputSpan`, `SpanRole`, `RenderedSegment`).
- Consumed by: `wave-6-phase-2-multiline-layout-budget-and-spans` and `wave-6-phase-3-title-renderer-and-golden-verification`.
