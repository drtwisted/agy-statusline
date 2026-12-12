# Proposal

## Why

Antigravity CLI's `title` hook requires clean single-line plain text with zero ANSI/OSC escapes or control characters and optional tab-width truncation (`E10`), and Wave 6 needs a cohesive `RenderEngine` public facade verified end-to-end across all 6 built-in presets, 5 mock scenarios, and 11 Wave 1 payload fixtures before Wave 7 wires up the CLI binary.

## What Changes

- Implement `src/render/title.rs`:
  - Single-line plain-text renderer for `config.title` (`TitleConfig`), evaluating `title.widgets` via `WidgetRegistry`, dropping style/hyperlink metadata, stripping any residual ANSI/OSC escapes and control characters, collapsing newlines/tabs into spaces, omitting hidden/empty widgets cleanly without duplicate separators, joining with `title.separator`, and applying grapheme-safe `...` truncation when `title.max_length` is exceeded.
  - Structured `RenderedTitle` result (`text: String`, `display_width: usize`, `truncated: bool`) usable by both Wave 7 (`--title`) and Wave 8 (top Window Title preview bar).
- Finalize `src/render/mod.rs`:
  - Export a clean, unified `RenderEngine` facade (wrapping `WidgetRegistry`, `SeparatorRenderer`, and `RenderPostProcessor`) with `render_status_line(...)` and `render_title(...)` entry points and clean public re-exports for Waves 7 and 8.
- Add comprehensive integration & golden-snapshot verification in `tests/render_engine_integration.rs` (plus committed snapshots under `tests/snapshots/`):
  - Verify all 6 Wave 2 built-in presets (`default`, `minimal`, `compact`, `detailed`, `high-contrast`, `nerd-font`) across all 5 `MockScenario` states and all 11 Wave 1 payload fixtures.
  - Assert strict `display_width <= terminal_width` compliance (including `narrow_terminal_40.json` and `wide_terminal_160.json`), plain-text `--title` purity via `tests/harness/mod.rs`, OSC 8 hyperlink rendering & plain degradation, and TUI `hit_test` invariants.

## Capabilities

### New Capabilities
- `render-title-and-engine-facade`: Single-line plain-text `--title` renderer (`E10`), unified `RenderEngine` facade, and end-to-end preset, mock, fixture, width-compliance, and golden-snapshot verification.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-6-layout-and-rendering-engine/`.
- Depends on: `wave-6-phase-1-width-color-and-style-pipeline`, `wave-6-phase-2-multiline-layout-budget-and-spans`.
- Consumed by: Wave 7 (CLI piped `statusLine` and `--title` modes, `preview` subcommand) and Wave 8 (interactive workbench TUI bottom status bar and top title preview).
