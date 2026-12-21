# Spec Delta

## ADDED Requirements

### Requirement: ThemePalette semantic style cascade for span roles, severities, and separators
The style module SHALL resolve `ThemePalette` below `WidgetInstance` overrides, `inherit_colors`, and `OutputSpan.fg_hint` and above `globals.fg`/`globals.bg`, mapping `Muted`/`Paren`/`Label` spans to `palette.muted`, `Icon`/`Value`/`Normal` spans to elevated `Severity` then widget/category accents and `palette.fg`, gating `palette.bg` on `globals.use_theme_bg`, and styling default separators via `palette.separator`.

#### Scenario: Resolving role, severity, widget/category accent, and transparent-vs-themed background precedence
- **WHEN** context-aware style resolution evaluates spans across `Icon`, `Label`, `Value`, `Paren`, and `Muted` roles for normal and elevated (`Info`, `Success`, `Warning`, `Critical`) severities under an active `ThemePalette` with `use_theme_bg` toggled `false` vs. `true`
- **THEN** explicit `instance.fg`/`bg`, `inherit_colors`, and `span.fg_hint` take highest precedence, `Paren`/`Muted` resolve `palette.muted`, `Label` resolves `palette.muted` before widget/category accents, `Icon`/`Value`/`Normal` resolve elevated severity before widget override then category accent then `palette.fg`, `palette.bg` applies only when `use_theme_bg == true`, and `resolve_separator_style` resolves `palette.separator -> palette.muted -> palette.fg -> globals.fg`

#### Scenario: Preserving compatibility with existing callers when no ThemePalette is configured
- **WHEN** `globals.palette` is `None` or legacy `resolve_span_style` is invoked directly without palette context
- **THEN** resolved foreground, background, bold, and dim attributes match existing Wave 6 behavior identically
