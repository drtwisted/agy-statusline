# Proposal

## Why

Once `ThemePalette` and `use_theme_bg` exist on `GlobalConfig`, the rendering style pipeline must resolve palette tokens across `SpanRole`, `RenderedSegment.severity`, widget IDs, widget categories, and default separators—strictly below explicit `WidgetInstance` overrides and `OutputSpan.fg_hint`—so every status bar automatically renders distinct, severity-responsive widget colors.

## What Changes

- Extend `src/render/style.rs` (and re-exports in `src/render/mod.rs`):
  - Add `SpanStyleContext<'a>` (`widget_type`, `category: Option<WidgetCategory>`, `severity: Severity`) plus `resolve_span_style_with_context` and `resolve_widget_base_style_with_context`, keeping existing `resolve_span_style` and `resolve_widget_base_style` delegating for backward compatibility.
  - Implement deterministic `ThemePalette` precedence:
    - `fg`: `instance.fg` -> `inherit_colors` -> `span.fg_hint` -> `ThemePalette` (`Muted`/`Paren` -> `palette.muted`; `Label` -> `palette.muted -> widget/category accent -> palette.fg`; `Icon`/`Value`/`Normal` -> non-`Normal` `severity` -> `palette.widgets[id]` -> `palette.categories[cat.id()]` -> `palette.fg`) -> `globals.fg`.
    - `bg`: `instance.bg` -> `inherit_colors` -> `(globals.use_theme_bg ? palette.bg : None)` -> `globals.bg`.
  - Update `resolve_separator_style` to resolve `fg = palette.separator -> palette.muted -> palette.fg -> globals.fg` and `bg = (globals.use_theme_bg ? palette.bg : None) -> globals.bg`.
- Update `src/render/layout.rs`:
  - Resolve each evaluated widget's `Option<WidgetCategory>` via `registry.get(&instance.widget_type)` and pass `SpanStyleContext` (including `segment.severity`) into `resolve_widget_base_style_with_context` and `resolve_span_style_with_context`.
- Add unit and integration tests in `src/render/style.rs`, `tests/render_width_color_style.rs`, `tests/render_multiline_layout.rs`, and `tests/render_engine_integration.rs` verifying role/severity/widget/category precedence, `use_theme_bg` false vs. true, separator styling, and zero regression when `globals.palette` is `None`.

## Capabilities

### New Capabilities
- *(none — implements Wave 2's palette style cascade)*

### Modified Capabilities
- `render-width-color-and-style`: Extend span, widget base, and separator style resolution to honor `ThemePalette` roles, `RenderedSegment.severity`, widget/category accents, and `use_theme_bg`.

## Impact

- **Parent Wave:** `openspec/changes/epic-2-workbench-themes-wave-2-nerd-font-and-palettes/`
- **Depends on:** `epic-2-workbench-themes-wave-2-phase-1-theme-schema-and-preset-composition`.
- **Consumed by:** Wave 3 (`epic-2-workbench-themes-wave-3-color-theme-catalog`) and Wave 4 (`epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux`).
