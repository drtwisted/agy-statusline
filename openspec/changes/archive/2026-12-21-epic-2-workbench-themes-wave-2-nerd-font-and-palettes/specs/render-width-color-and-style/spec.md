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

### Requirement: Deterministic Nerd Font resolution in RenderOptions
`RenderOptions` SHALL carry injectable `nerd_font_override` and `nerd_font_detected` flags so `resolve_nerd_font(&globals)` evaluates `nerd_font_override` -> `globals.nerd_font` (`On` => `true`, `Off` => `false`, `Auto` => `nerd_font_detected.unwrap_or(false)`), keeping `RenderOptions::default()` pure and deterministic (`false`) while `RenderOptions::from_env()` and `CliEnv::to_render_options()` supply cached host detection.

#### Scenario: Evaluating RenderOptions Nerd Font precedence without host environment leakage
- **WHEN** `RenderOptions::default()` and `RenderOptions` configured with `nerd_font_detected = Some(true)` or `nerd_font_override = Some(false)` resolve `NerdFontMode::Auto`, `On`, and `Off`
- **THEN** `RenderOptions::default()` resolves `Auto` to `false` with zero filesystem access, `nerd_font_detected = Some(true)` resolves `Auto` to `true` and `Off` to `false`, and `nerd_font_override` overrides all config modes
