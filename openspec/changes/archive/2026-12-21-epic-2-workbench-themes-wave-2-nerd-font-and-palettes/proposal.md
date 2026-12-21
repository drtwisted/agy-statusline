# Proposal

## Why

Today `Preset` conflates widget layout and visual styling into a single untyped struct, `GlobalConfig` lacks a semantic color palette capable of coloring different widgets and severity escalations distinctly, and Nerd Font icons are hardcoded inside one `"nerd-font"` preset rather than being available across all themes. Wave 2 builds the schema, style-cascade, preset-composition, and universal Nerd Font primitives that power Wave 3's community color themes and Wave 4's TUI overhaul.

## What Changes

- Investigate and specify Wave 2 of `epic-2-workbench-themes` covering the 3-kind theme schema (`layout`, `color`, `compound`), per-widget semantic `ThemePalette` style cascade, orthogonal `apply_preset` composition, and universal Nerd Font detection + widget icon defaults:
  - Add `ThemeKind` (`layout`, `color`, `compound`, defaulting omitted user-preset `kind` to `compound`) and partition `Preset` / `apply_preset` so `layout` updates lines/title and structural globals while keeping active colors, `color` updates `ThemePalette` and color globals while keeping widget lines/title, and `compound` updates both.
  - Design `ThemePalette` in `GlobalConfig` supporting base/muted/separator colors, semantic severity colors (`info`, `success`, `warning`, `critical`), widget-category accents, and per-widget color overrides, and wire `RenderedSegment.severity` + widget identity into `src/render/style.rs` below explicit `WidgetInstance.fg`/`bg` overrides.
  - Introduce global Nerd Font mode (`auto | on | off`) with cached local OS font-directory auto-detection and deterministic `RenderOptions`/`CliEnv` test injection, add canonical `default_nerd_icon` glyphs across built-in widgets, and enrich `ICON_OPTION` quick-pick presets with Nerd Font icons.
- **Handoff Output:** Atomic Tier 3 Phase changes named `epic-2-workbench-themes-wave-2-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `theme-palettes-and-nerd-font`: Wave-level contract for `ThemeKind` (`layout`, `color`, `compound`), per-widget and severity-aware `ThemePalette` resolution, orthogonal preset application, and universal `auto | on | off` Nerd Font detection and default widget icons.

### Modified Capabilities
- `config-schema-and-defaults`: Add backward-compatible `ThemePalette` and `NerdFontMode` (`auto | on | off`) configuration fields under `GlobalConfig` while preserving `schemaVersion: 1` round-tripping.
- `config-presets-and-import-export`: Add `ThemeKind` (`layout`, `color`, `compound`) to `Preset` and kind-aware non-destructive composition to `apply_preset` and user preset loading.
- `render-width-color-and-style`: Extend `resolve_span_style`, `resolve_widget_base_style`, and `resolve_separator_style` to resolve `ThemePalette` widget/category accents, `SpanRole` muted/paren tokens, and `RenderedSegment.severity` colors below explicit instance overrides.
- `widget-system`: Add canonical default Nerd Font glyph resolution across built-in widgets when Nerd Font mode is active and effective `raw` is `false`.

## Impact

- **Parent Epic:** `openspec/changes/epic-2-workbench-themes/`
- **Depends on:** `epic-2-workbench-themes-wave-1-quota-and-models` (mock model baselines and catalog widget stability).
- **Consumed by:** `epic-2-workbench-themes-wave-3-color-theme-catalog` (authors built-in `Layout`, `Color`, and `Compound` themes against Wave 2's schema) and `epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux` (consumes `ThemeKind`, `ThemePalette`, and Nerd Font mode in the TUI).
- **Open Questions to Investigate:**
  1. What exact JSON structure and field names should `ThemePalette` use in `GlobalConfig` and user preset `.json` files (e.g., `fg`, `bg`, `muted`, `separator`, `info`, `success`, `warning`, `critical`, `categories`, `widgets`, plus `use_theme_bg` / terminal-transparent background control)?
  2. How should `resolve_span_style` combine `SpanRole` (`Icon`, `Label`, `Value`, `Paren`, `Muted`) with `RenderedSegment.severity` (`Normal`, `Success`, `Info`, `Warning`, `Critical`) and per-widget palette accents so labels/parens stay readable while values/icons highlight widget identity and severity alerts?
  3. Which exact Nerd Font codepoints (Nerd Fonts v3 Material/FA/Octicons BMP/SMP safe widths) should each of the 23 built-in widgets return from `default_nerd_icon`, and how does an explicit `options.icon = ""` suppress the default Nerd Font icon while `options.icon` omitted uses it?
  4. Which OS font paths and filename heuristics should `NerdFontMode::Auto` scan on macOS, Linux, and Windows, and how is `RenderOptions` pinned so existing unit/golden tests stay 100% deterministic across machines with or without Nerd Fonts installed?
