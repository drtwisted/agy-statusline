# Tasks

## 1. Separator Slot Context and Trailing Widget Separator Override

- [x] 1.1 Add `nerd_font: bool` to `SeparatorSlotContext` and update `StandardSeparatorRenderer::render_separator` in `src/render/pipeline.rs` to enforce precedence (explicit `separator` widget -> `left_instance.separator` with `Some("")` suppression -> `globals.default_separator`) and apply `sanitize_symbol` + `degrade_separator_for_nerd_font_off` when `!ctx.nerd_font`. Verify `cargo test --lib render::pipeline`.

## 2. Layout Engine Caps, Merged Outer Capsules, Overflow, and Center-Mode

- [x] 2.1 Integrate outer-capsule cap resolution (`src/render/caps.rs`), cap width budgeting across flex expansion and Stage 2/3 narrow-terminal truncation, `WidgetHitSpan`-tagged cap `StyledRun` emission, and `CenterMode::Literal` / `CenterMode::Mirror` viewport-midpoint (and unbounded `flex_spacer`) cap swapping into `src/render/layout.rs`. Verify `cargo test --lib render::layout`.

## 3. Comprehensive Unit, Preview, and Regression Verification

- [x] 3.1 Add unit and integration tests in `src/render/layout.rs`, `src/render/pipeline.rs`, and `tests/` covering: global & per-widget caps (`None`, `Some("")`, custom), auto pill-blend & explicit cap fg overrides, merged outer capsules (`Merge` and `MergeNoPadding`), trailing per-widget separator overrides & suppression, `CenterMode::Literal` vs `CenterMode::Mirror` across even/odd/unbounded widths, Stage 2/3 truncation width guarantees, `hit_test` over cap columns, CLI `preview` output, and zero `U+E000..=U+F8FF` Nerd Font Off parity. Verify `cargo test` passes.
- [x] 3.2 Run `cargo clippy --all-targets -- -D warnings` and `cargo test`, confirming zero warnings and zero regressions across all test suites.
