# Design

## Context

See `proposal.md` and parent wave `openspec/changes/wave-6-layout-and-rendering-engine/design.md` (Decisions 1 and 4). Wave 6 Phase 1 establishes the pure, zero-I/O, zero-new-dependency rendering primitives under `src/render/` (`width.rs`, `color.rs`, `style.rs`) required by Phase 2's multi-line layout engine and Phase 3's `--title` renderer.

## Goals / Non-Goals

**Goals:**
- Deliver shared escape-free grapheme width measurement, ANSI stripping, and grapheme-safe `...` truncation in `src/render/width.rs`.
- Deliver pure `ColorLevel` detection, RGB/Ansi256/Basic16 downsampling, ANSI SGR emission, and ST-terminated OSC 8 hyperlink emission in `src/render/color.rs`.
- Deliver deterministic widget/span style cascade resolution (`fg`, `bg`, `bold`, `dim`, `dim_parens`, `inherit_colors`, `global_bold`) and `MergeMode`/`PaddingSpec` boundary helpers in `src/render/style.rs`.
- Export clean public items from `src/render/mod.rs` with thorough unit and integration tests.

**Non-Goals:**
- Multi-line layout, separator insertion/pruning, flex spacer expansion, or `WidgetHitSpan` tracking (owned by Phase 2).
- `--title` rendering or unified `RenderEngine` facade (owned by Phase 3).
- Adding external crates or using `unsafe` code (`unsafe_code = "deny"`).

## Decisions

### Decision 1: Per-Grapheme Width Normalization (`src/render/width.rs`)
- **Choice:** Iterate `UnicodeSegmentation::graphemes(plain, true)` and compute `grapheme_width(g)`:
  - All chars satisfy `ch.is_control()` -> `0`.
  - Contains any Private Use Area codepoint (`\u{e000}..=\u{f8ff}`, `\u{f0000}..=\u{ffffd}`, `\u{100000}..=\u{10fffd}`) -> `1` (Nerd Font Mono single-cell icons like `\u{e0a0}`, `\u{f07b}`, `\u{e0b1}`).
  - Compound emoji indicators: contains ZWJ (`\u{200d}`), emoji variation selector VS16 (`\u{fe0f}`), enclosing keycap (`\u{20e3}`), or at least two regional indicator symbols (`\u{1f1e6}..=\u{1f1ff}`) -> `2`.
  - Otherwise use `UnicodeWidthStr::width(g).min(2)` (handling ASCII = 1, combining-only = 0, CJK/single emoji = 2).
- **Rationale:** Prevents `unicode-width 0.2` from over-counting multi-codepoint ZWJ emoji clusters while remaining 100% consistent with standard single-cell Nerd Font glyphs and `tests/harness/mod.rs`.

### Decision 2: Pure Environment-Injected ColorLevel Resolution & Nearest-RGB Downsampling (`src/render/color.rs`)
- **Choice:** Split `resolve_color_level(requested, ColorEnv)` (pure, deterministic) from `detect_color_level(requested)` (reads `NO_COLOR`, `COLORTERM`, `TERM` only for `ColorLevel::Auto`). Downsample colors via standard xterm-256 RGB lookup table (`0..=15` ANSI standard RGB, `16..=231` 6x6x6 cube `[0, 95, 135, 175, 215, 255]`, `232..=255` grayscale `8 + 10*(i - 232)`) minimizing squared Euclidean RGB distance for `Truecolor -> Ansi256` and `Truecolor/Ansi256 -> Basic16`.
- **Rationale:** Deterministic unit tests without mutating global environment variables, accurate color fidelity across terminals, and zero external dependencies.
- **SGR & OSC 8 Contract:** `ResolvedColorLevel::None` suppresses all SGR codes (`fg`, `bg`, `bold`, `dim`). OSC 8 wraps span text with `\x1b]8;;<sanitized_url>\x1b\\` and `\x1b]8;;\x1b\\` (defensively stripping ASCII control characters from URLs before emitting).

### Decision 3: Style Precedence & Adjacent Merge Boundary Rules (`src/render/style.rs`)
- **Choice:**
  - `fg`: `instance.fg` -> (`globals.inherit_colors` ? `inherited.fg` : `None`) -> `span.fg_hint` -> `globals.fg`.
  - `bg`: `instance.bg` -> (`globals.inherit_colors` ? `inherited.bg` : `None`) -> `globals.bg`.
  - `bold`: `instance.bold` -> `span.bold_hint` -> `globals.global_bold`.
  - `dim`: explicit `instance.dim == Some(false)` forces `false`; `instance.dim == Some(true)` forces `true`; otherwise `true` when `(span.role == SpanRole::Paren && instance.dim_parens == Some(true))` or `span.dim_hint == Some(true)` or `(span.role == SpanRole::Muted && span.dim_hint != Some(false))`.
  - `resolve_slot_padding(default_padding, merged_with_prev, next_merges_into_this)`: zeroes `left` when `merged_with_prev == MergeNoPadding` and zeroes `right` when `next_merges_into_this == MergeNoPadding`.
- **Rationale:** Cleanly satisfies all Wave 2 presets (`high-contrast` no-dim rule, `compact` zero-padding, `default`/`detailed` span hints) and Wave 5 `SpanRole` contracts.

## Risks / Trade-offs

- **Exact ANSI-16 RGB reference palette varies slightly across terminal themes** -> Mitigated by using the canonical xterm 16-color RGB table so downsampling is stable, intuitive, and 100% deterministic across platforms.
- **Keep `src/render/width.rs` aligned with `tests/harness/mod.rs`** -> Verified explicitly in integration tests comparing `render::width::strip_ansi` / `display_width` outputs against canonical ANSI/OSC 8/Unicode inputs.
