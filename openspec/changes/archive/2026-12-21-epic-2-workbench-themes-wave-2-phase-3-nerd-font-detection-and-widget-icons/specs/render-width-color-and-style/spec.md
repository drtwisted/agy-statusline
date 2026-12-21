# Spec Delta

## ADDED Requirements

### Requirement: Deterministic Nerd Font resolution in RenderOptions
`RenderOptions` SHALL carry injectable `nerd_font_override` and `nerd_font_detected` flags so `resolve_nerd_font(&globals)` evaluates `nerd_font_override` -> `globals.nerd_font` (`On` => `true`, `Off` => `false`, `Auto` => `nerd_font_detected.unwrap_or(false)`), keeping `RenderOptions::default()` pure and deterministic (`false`) while `RenderOptions::from_env()` and `CliEnv::to_render_options()` supply cached host detection.

#### Scenario: Evaluating RenderOptions Nerd Font precedence without host environment leakage
- **WHEN** `RenderOptions::default()` and `RenderOptions` configured with `nerd_font_detected = Some(true)` or `nerd_font_override = Some(false)` resolve `NerdFontMode::Auto`, `On`, and `Off`
- **THEN** `RenderOptions::default()` resolves `Auto` to `false` with zero filesystem access, `nerd_font_detected = Some(true)` resolves `Auto` to `true` and `Off` to `false`, and `nerd_font_override` overrides all config modes
