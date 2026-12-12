# Tasks

## 1. Width Measurement, ANSI Stripping & Truncation

- [x] 1.1 Implement `src/render/width.rs` with `strip_ansi`, `grapheme_width`, `display_width_plain`, `display_width`, `TruncateResult`, and grapheme-safe `truncate_to_width` (handling ASCII, CJK, ZWJ/VS16/flag/keycap emoji, PUA Nerd Font glyphs, combining marks, and budgets `0`, `1..=3`, and `>= 4`), plus unit tests verified via `cargo test render::width`

## 2. Color Downsampling, SGR & OSC 8 Serialization

- [x] 2.1 Implement `src/render/color.rs` with `ResolvedColorLevel`, `ColorEnv`, `resolve_color_level`, `detect_color_level`, `ansi256_to_rgb`, `rgb_to_ansi256`, `rgb_to_basic16`, `downsample_color`, `write_sgr_open`, `write_osc8_open`, `format_styled_text`, `ANSI_RESET`, and `OSC8_CLOSE`, plus unit tests verified via `cargo test render::color`

## 3. Style Cascade, Merge Helpers & Module Exports

- [x] 3.1 Implement `src/render/style.rs` with `ResolvedStyle`, `InheritedColors`, `EffectivePadding`, `resolve_widget_base_style`, `resolve_span_style`, `resolve_separator_style`, `effective_merge_mode`, `suppresses_separator`, and `resolve_slot_padding`, wire exports in `src/render/mod.rs`, and verify via `cargo test render::style`

## 4. Phase 1 Integration Verification

- [x] 4.1 Add integration tests in `tests/render_width_color_style.rs` verifying cross-module width/ANSI/OSC 8 zero-width invariance, all `ColorLevel` downsampling paths, `dim_parens`/`inherit_colors`/`high-contrast` style rules, and merge boundary padding; verify the full suite with `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `openspec validate wave-6-phase-1-width-color-and-style-pipeline --strict`
