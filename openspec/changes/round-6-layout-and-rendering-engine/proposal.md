# Proposal

## Why

Rendered widgets still need to be assembled into clean, responsive multi-line ANSI status bars (for `statusLine`) and clean single-line plain text (for `--title`), respecting live terminal widths, Unicode/ANSI display widths, styling rules, and future v2 visual modes without clipping or garbling output.

## What Changes

- **Round 6 Investigation Scope (Element 6 — Layout & Rendering Engine):**
  - Design the **Multi-line ANSI Status Line Renderer (`E1`)**:
    - Unlimited independent lines with manual separators and flex spacers (`D2`) that right-align trailing widgets.
    - **Responsive Width Handling (`E2`)**: consumes live `stdin.terminal_width` (with env override fallback), measures true visible cell width (ANSI/OSC-8/emoji/grapheme aware), supports width budgets and priority hiding / graceful `...` truncation.
    - **Color & Styling Pipeline (`E3`, `E5`, `E9`)**: Basic 16, 256-color, and Truecolor hex; fg/bg, bold, dim (whole widget or parenthesized text), raw-value label stripping, adjacent-widget merging (`off` / `merge` / `merge no padding`), and global overrides (default padding both/left/right, default separator, inherit colors, global bold, minimalist mode, global fg/bg).
    - **Number Formatting (`E6`)**: precise / compact / whole modes with configurable decimals shared across numeric widgets.
  - Design the **Plain-Text Terminal Title Renderer (`E10`)**:
    - Single-line plain-text composition for `agy`'s `title` hook, automatically stripping ANSI/OSC escapes and control characters, applying optional max-character truncation for narrow terminal tabs.
  - Design **Extension Seams for v2 Visual Modes**:
    - Clean separator/background/style pipeline hooks so v2 **Gradients (`E4`)** (per-widget & whole-line hex stops) and **Powerline Mode (`E8`)** (caps, arrow/rounded separators, background continuity, cross-line column auto-alignment) can be layered in without rewriting core layout math.
  - Provide structured render output (rendered lines + per-widget cell bounding spans) so Round 8's TUI can highlight and mouse-hit-test individual widgets directly on the live bottom preview bar!
- **Handoff Output:** This investigation change will decompose its work into atomic implementation OpenSpec changes named `round-6-phase-<number>-<phase-title>`.

## Capabilities

### New Capabilities
- `layout-and-rendering-engine`: Multi-line width-aware ANSI rendering, color/style/merge/number-formatting pipeline, single-line plain-text `--title` rendering, hit-testable span metadata for the TUI, and v2 hooks for gradients and Powerline.

### Modified Capabilities

## Impact

- Parent architecture reference: `openspec/changes/agy-statusline-architecture/`.
- Depends on: Rounds 1 (stack/grapheme width libs), 2 (config schema), and 5 (widget output contract).
- Consumed by: Rounds 7 (CLI piped renderers) and 8 (TUI live preview & mouse hit-testing on the bottom status bar).
- **Open Questions to Investigate:**
  1. How should Unicode grapheme width, Nerd Font glyphs, emoji, and OSC 8 hyperlinks be measured consistently across terminals?
  2. When a line overflows `terminal_width`, what priority order governs shrinking flex spacers vs. truncating individual widgets vs. hiding low-priority widgets?
  3. How should the renderer expose per-widget column spans (`[startCol, endCol]`) so Round 8 can map mouse clicks on the bottom preview bar straight back to the clicked widget instance?
  4. What minimal pipeline abstraction keeps v1 simple while ensuring v2 Gradients (`E4`) and Powerline (`E8`) drop in cleanly?
