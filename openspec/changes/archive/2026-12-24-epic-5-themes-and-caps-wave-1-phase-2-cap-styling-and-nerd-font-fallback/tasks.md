# Tasks

## 1. Cap Styling, Mirror Table, and Nerd Font Off Fallback Module

- [x] 1.1 Create `src/render/caps.rs` and wire/re-export it in `src/render/mod.rs` (and expose `outer_bar_bg` in `src/render/style.rs` or `src/render/caps.rs`), implementing `CapSide`, `ResolvedCap`, `sanitize_symbol`, `resolve_cap_symbol`, `resolve_cap_fg`, `resolve_cap_style`, `mirror_cap_str`, `degrade_separator_for_nerd_font_off`, and `resolve_cap_for_slot`. Verify `cargo clippy --all-targets -- -D warnings` compiles cleanly.

## 2. Exhaustive Pure Unit Tests and Workspace Verification

- [x] 2.1 Add thorough unit tests in `src/render/caps.rs` covering: `None` / `Some("")` / `Some(sym)` cap inheritance & ANSI/control sanitization; auto pill-blend on transparent vs `use_theme_bg` bars; same-bg safety fallback to `widget.fg`; explicit `instance` and `globals` `start_cap_fg`/`end_cap_fg` precedence; `mirror_cap_str` involution (double-mirror identity), display-width preservation, and multi-grapheme reversal; and Nerd Font Off PUA degradation (solid PUA caps on bg vs transparent widgets, thin PUA separators, unknown PUA stripping, and zero `U+E000..=U+F8FF` assertion). Verify `cargo test --lib render::caps`.
- [x] 2.2 Run full workspace checks (`cargo test` and `cargo clippy --all-targets -- -D warnings`) and confirm zero regressions or warnings.
