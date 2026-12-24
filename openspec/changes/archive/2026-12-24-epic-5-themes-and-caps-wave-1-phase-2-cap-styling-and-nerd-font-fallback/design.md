# Design

## Context

Phase 2 of `epic-5-themes-and-caps-wave-1-caps-and-center-mode` builds the pure rendering primitives in `src/render/caps.rs` (and helper exports in `src/render/style.rs` / `src/render/mod.rs`) that Phase 3 will plug into `src/render/layout.rs` and `src/render/pipeline.rs`. See parent `openspec/changes/epic-5-themes-and-caps-wave-1-caps-and-center-mode/design.md` (Decisions 2, 5, and 6).

## Goals / Non-Goals

**Goals:**
- Provide a clean, panic-free, pure module `src/render/caps.rs` with well-documented public helpers consumed by Phase 3 and future TUI previews (Wave 2):
  - `CapSide` (`Start`, `End`)
  - `ResolvedCap { pub text: String, pub style: ResolvedStyle }`
  - `outer_bar_bg(globals: &GlobalConfig) -> Option<ColorSpec>`
  - `sanitize_symbol(raw: &str) -> String` (strips ANSI escapes via `strip_ansi` and ASCII control chars)
  - `resolve_cap_symbol(instance: &WidgetInstance, globals: &GlobalConfig, side: CapSide) -> Option<String>`
  - `resolve_cap_style(instance: &WidgetInstance, globals: &GlobalConfig, widget_base_style: ResolvedStyle, side: CapSide) -> ResolvedStyle`
  - `mirror_cap_str(input: &str) -> String`
  - `resolve_rendered_cap(instance: &WidgetInstance, globals: &GlobalConfig, widget_base_style: ResolvedStyle, side: CapSide, mirrored: bool, nerd_font: bool) -> Option<ResolvedCap>` (note: when right-side `center_mode` swaps slots, caller passes the source `CapSide` for symbol/fg lookup and whether `mirror_cap_str` applies, or passes explicit symbol + explicit_fg — designing `resolve_rendered_cap_from_spec` cleanly handles both normal and swapped slots!)
  - `degrade_separator_for_nerd_font_off(raw: &str) -> String`
- Guarantee zero `U+E000..=U+F8FF` codepoints in any output when `nerd_font == false`.

**Non-Goals:**
- Integrating caps, trailing separator overrides, or `center_mode` into `src/render/layout.rs` or `StandardSeparatorRenderer` (Phase 3).

## Decisions

1. **Swapped-slot color & symbol API clarity:**
   - Provide `resolve_cap_for_slot(raw_symbol: &str, explicit_fg: Option<ColorSpec>, globals: &GlobalConfig, widget_base_style: ResolvedStyle, mirror_glyphs: bool, nerd_font: bool) -> Option<ResolvedCap>` alongside the convenience wrapper `resolve_cap_symbol` / `resolve_cap_fg`.
   - When `center_mode` swaps leading and trailing cap slots on a right-side capsule in Phase 3, the leading slot uses the trailing cap's symbol & `end_cap_fg` styled against the leading edge widget's `base_style`, and the trailing slot uses the leading cap's symbol & `start_cap_fg` styled against the trailing edge widget's `base_style`. Having a slot-level pure helper makes Phase 3 trivial and bug-free!
2. **Solid PUA cap Nerd Font Off styling:**
   - When `nerd_font == false` and a cap contains solid PUA cap glyphs (`U+E0B0`, `U+E0B2`, `U+E0B4`, `U+E0B6`, `U+E0B8`, `U+E0BA`, `U+E0BC`, `U+E0BE`, `U+E0C0`, `U+E0C2`, `U+E0C4`, `U+E0C6`, `U+E0C8`, `U+E0CA`, `U+E0CC`, `U+E0CE`, `U+E0D2`, `U+E0D4`):
     - If `has_distinct_widget_bg` (`widget_base_style.bg.is_some() && widget_base_style.bg != outer_bar_bg(globals)`), emit a 1-cell space `" "` styled with `ResolvedStyle { fg: widget_base_style.fg, bg: widget_base_style.bg, bold: false, dim: false }` so the pill renders as a clean padded solid rectangle preserving exact pill width!
     - Otherwise (transparent or same-bg widget), strip solid PUA caps to `""`.
   - Mixed strings (e.g., `" \u{e0b1} "`) preserve surrounding non-PUA text while mapping thin PUA chars (`U+E0B1`/`U+E0B3` -> `"│"`, `U+E0B5`/`U+E0B7`/`U+E0C1`/`U+E0C3` -> `"·"`, `U+E0B9`/`U+E0BB` -> `"/"`, `U+E0BD`/`U+E0BF` -> `"\\"`) and stripping unknown BMP PUA (`U+E000..=U+F8FF`).
3. **Directional mirror table (`mirror_cap_str`):**
   - Reverse grapheme clusters (`unicode_segmentation::UnicodeSegmentation::graphemes(input, true).rev()`) and map each single-char directional glyph to its symmetric counterpart (`\u{e0b0}<->\u{e0b2}`, `\u{e0b1}<->\u{e0b3}`, `\u{e0b4}<->\u{e0b6}`, `\u{e0b5}<->\u{e0b7}`, `\u{e0b8}<->\u{e0ba}`, `\u{e0b9}<->\u{e0bb}`, `\u{e0bc}<->\u{e0be}`, `\u{e0bd}<->\u{e0bf}`, `\u{e0c0}<->\u{e0c2}`, `\u{e0c1}<->\u{e0c3}`, `\u{e0c4}<->\u{e0c6}`, `\u{e0c5}<->\u{e0c7}`, `\u{e0c8}<->\u{e0ca}`, `\u{e0cc}<->\u{e0ce}`, `\u{e0d2}<->\u{e0d4}`, `▌<->▐`, `(<->)`, `[<->]`, `{<->}`, `<<->>`, `‹<->›`, `«<->»`, `⟨<->⟩`, `◤<->◥`, `◣<->◢`, `/<->\`).

## Risks / Trade-offs

- **Dead-code clippy warnings before Phase 3 calls the module → Mitigation:** Re-export the public cap helpers cleanly from `src/render/mod.rs` (a library crate `pub` API) so `cargo clippy --all-targets -- -D warnings` passes with zero warnings!
