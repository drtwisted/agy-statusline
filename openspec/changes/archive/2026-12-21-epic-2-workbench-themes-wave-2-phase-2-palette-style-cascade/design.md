# Design

## Context

See `proposal.md` for motivation and parent wave `openspec/changes/epic-2-workbench-themes-wave-2-nerd-font-and-palettes/design.md` (Decision 2) for the overall architecture.

Phase 1 added `ThemePalette` and `use_theme_bg` to `GlobalConfig`. Currently:
- `src/render/style.rs` resolves `resolve_span_style`, `resolve_widget_base_style`, and `resolve_separator_style` without inspecting `globals.palette`, `globals.use_theme_bg`, `RenderedSegment.severity`, or `WidgetCategory`.
- `src/render/layout.rs` evaluates widgets via `registry.render_widget(...)` inside `evaluate_line_widgets`, then resolves styles in `normalize_tokens` without passing widget category or segment severity.
- `src/render/mod.rs` re-exports style helpers publicly.

## Goals / Non-Goals

**Goals:**
- Add `SpanStyleContext<'a>`, `resolve_span_style_with_context`, and `resolve_widget_base_style_with_context` in `src/render/style.rs`, re-exported from `src/render/mod.rs`.
- Update `resolve_separator_style` to resolve `palette.separator -> palette.muted -> palette.fg -> globals.fg` for `fg` and `use_theme_bg`-gated `palette.bg -> globals.bg` for `bg`.
- Keep existing `resolve_span_style` and `resolve_widget_base_style` source-compatible by delegating to the context-aware helpers with `SpanStyleContext::new(&instance.widget_type, None, Severity::Normal)`.
- Wire widget category lookup (`registry.get(&instance.widget_type).map(|w| w.descriptor().category)`) and `segment.severity` through `src/render/layout.rs` into `resolve_widget_base_style_with_context` and `resolve_span_style_with_context`.

**Non-Goals:**
- Nerd Font detection or `RenderOptions` Nerd Font flags (Phase 3).
- Built-in community color theme palettes (Wave 3) or TUI chrome styling (Wave 4).
- Modifying `FlexSpacer` styling (remains `ResolvedStyle::NONE` to preserve Wave 6 layout invariants).

## Decisions

### Decision 1: `SpanStyleContext<'a>` and Palette Cascade Precedence
- **Choice:**
  - Define `SpanStyleContext<'a>` in `src/render/style.rs`:
    ```rust
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SpanStyleContext<'a> {
        pub widget_type: &'a str,
        pub category: Option<WidgetCategory>,
        pub severity: Severity,
    }
    ```
    with `pub const fn new(widget_type: &'a str, category: Option<WidgetCategory>, severity: Severity) -> Self`.
  - Helper functions (internal to `src/render/style.rs`):
    - `palette_bg(globals: &GlobalConfig) -> Option<ColorSpec>`: `globals.use_theme_bg.then(|| globals.palette.as_ref().and_then(|p| p.bg)).flatten()`.
    - `palette_widget_or_category_accent(palette: &ThemePalette, ctx: SpanStyleContext<'_>) -> Option<ColorSpec>`: `palette.widgets.get(ctx.widget_type).copied().or_else(|| ctx.category.and_then(|c| palette.categories.get(c.id()).copied()))`.
    - `palette_severity_color(palette: &ThemePalette, severity: Severity) -> Option<ColorSpec>`: `Normal => None`, `Info => palette.info`, `Success => palette.success`, `Warning => palette.warning`, `Critical => palette.critical`.
  - `resolve_span_style_with_context(span, instance, globals, inherited, ctx)`:
    - `fg`: `instance.fg` -> `(globals.inherit_colors ? inherited.fg : None)` -> `span.fg_hint` -> `globals.palette` cascade -> `globals.fg`, where the palette cascade is:
      - `SpanRole::Muted | SpanRole::Paren` => `palette.muted.or(palette.fg)`
      - `SpanRole::Label` => `palette.muted.or_else(|| palette_widget_or_category_accent(palette, ctx)).or(palette.fg)`
      - `SpanRole::Icon | SpanRole::Value | SpanRole::Normal` => `palette_severity_color(palette, ctx.severity).or_else(|| palette_widget_or_category_accent(palette, ctx)).or(palette.fg)`
    - `bg`: `instance.bg` -> `(globals.inherit_colors ? inherited.bg : None)` -> `palette_bg(globals)` -> `globals.bg`.
    - `bold` & `dim`: unchanged Wave 6 rules.
  - `resolve_widget_base_style_with_context(instance, globals, inherited, ctx)`:
    - `fg`: `instance.fg` -> `(globals.inherit_colors ? inherited.fg : None)` -> `globals.palette` (`palette_severity_color` -> `palette_widget_or_category_accent` -> `palette.fg`) -> `globals.fg`.
    - `bg`: `instance.bg` -> `(globals.inherit_colors ? inherited.bg : None)` -> `palette_bg(globals)` -> `globals.bg`.
    - `bold` & `dim`: unchanged Wave 6 rules.
  - `resolve_separator_style(globals)`:
    - `fg`: `globals.palette.as_ref().and_then(|p| p.separator.or(p.muted).or(p.fg)).or(globals.fg)`
    - `bg`: `palette_bg(globals).or(globals.bg)`
    - `bold`: `globals.global_bold`, `dim: false`.
  - Legacy `resolve_span_style` and `resolve_widget_base_style` delegate with `SpanStyleContext::new(&instance.widget_type, None, Severity::Normal)`. Note `resolve_widget_base_style` and `resolve_separator_style` drop `const` because `Option<ThemePalette>` contains heap-allocated `BTreeMap`s (no callers use them in `const` contexts).
- **Rationale:** Matches Wave 2's exact precedence hierarchy while keeping existing callers source-compatible and ensuring widget padding carries the same `use_theme_bg`-gated background as spans.
- **Alternatives Considered:** Changing `resolve_span_style` in place would break existing unit/integration tests and downstream callers.

### Decision 2: Wiring Category and Severity in `src/render/layout.rs`
- **Choice:**
  - Store `category: Option<WidgetCategory>` on `EvaluatedToken<'a>`, populated once in `evaluate_line_widgets` via `registry.get(&instance.widget_type).map(|w| w.descriptor().category)`.
  - In `normalize_tokens`, construct `let style_ctx = SpanStyleContext::new(&tok.instance.widget_type, tok.category, segment.severity);` and pass it into `resolve_widget_base_style_with_context` and `resolve_span_style_with_context`.
- **Rationale:** Looks up each widget in `registry` at most once per evaluation pass without threading `registry` into `normalize_tokens` (which may run multiple times during Stage 2 priority pruning).
- **Alternatives Considered:** Passing `registry` into `normalize_tokens` would re-query the registry on every Stage 2 pruning iteration.

## Risks / Trade-offs

- **[Explicit `separator` widget styling under `StandardSeparatorRenderer`]** → Explicit `separator` widgets emit `OutputSpan`s styled via `resolve_span_style` (`SpanStyleContext` with `widget_type = "separator"`), so setting `palette.widgets["separator"]` or `palette.fg` works naturally, while default separators (`globals.default_separator`) use `resolve_separator_style` (`palette.separator -> palette.muted -> palette.fg -> globals.fg`).
- **[`InheritedColors::advance` when `inherit_colors == true`]** → Preserves Wave 6 semantics: explicit `instance.fg`/`bg` and `span.fg_hint` propagate ahead of palette defaults.
