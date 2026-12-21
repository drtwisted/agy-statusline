# Tasks

## 1. Palette Style Cascade (`src/render/style.rs` & `src/render/mod.rs`)

- [x] 1.1 Add `SpanStyleContext<'a>`, `resolve_span_style_with_context`, and `resolve_widget_base_style_with_context` in `src/render/style.rs` (re-exported from `src/render/mod.rs`), update `resolve_separator_style` to resolve `palette.separator -> palette.muted -> palette.fg -> globals.fg` and `use_theme_bg`-gated `palette.bg -> globals.bg`, keep legacy `resolve_span_style` and `resolve_widget_base_style` delegating for backward compatibility, add unit and integration tests in `src/render/style.rs` and `tests/render_width_color_style.rs` covering every `SpanRole`, `Severity`, widget/category accent, `use_theme_bg` false vs. true, separator fallback chain, and explicit override precedence, and verify `cargo test --lib render::style && cargo test --test render_width_color_style` passes.

## 2. Layout Registry-Category & Segment-Severity Wiring (`src/render/layout.rs`)

- [x] 2.1 Capture each evaluated widget's `Option<WidgetCategory>` via `registry.get(&instance.widget_type).map(|w| w.descriptor().category)` in `src/render/layout.rs` and pass `SpanStyleContext::new(&tok.instance.widget_type, tok.category, segment.severity)` into `resolve_widget_base_style_with_context` and `resolve_span_style_with_context`, add integration tests in `tests/render_multiline_layout.rs` and `tests/render_engine_integration.rs` verifying per-widget accents, category fallback, muted labels/parens, severity escalation (`Normal` vs. `Warning`/`Critical`), `use_theme_bg` transparency vs. surface fill across spans/padding/separators, explicit `instance.fg` overrides, and zero regression when `globals.palette` is `None`, and verify `cargo test --lib render:: && cargo test --test render_multiline_layout --test render_engine_integration` passes.

## 3. End-to-End Workspace Verification

- [x] 3.1 Run `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, `openspec validate epic-2-workbench-themes-wave-2-phase-2-palette-style-cascade --strict`, and `decisions.py validate --change epic-2-workbench-themes-wave-2-phase-2-palette-style-cascade --strict` and confirm all pass with zero warnings or regressions.
