# theme-palettes-and-nerd-font Specification

## Purpose

Defines the Wave 2 contract for orthogonal `ThemeKind` (`layout`, `color`, `compound`) preset composition, semantic per-widget and severity-aware `ThemePalette` styling with terminal-transparent background control, universal `auto | on | off` Nerd Font detection and canonical widget icons across all 33 built-in widgets, and the three-phase Tier 3 decomposition of `epic-2-workbench-themes-wave-2-nerd-font-and-palettes`.

## Requirements

### Requirement: Three-kind theme taxonomy and orthogonal preset composition
Every built-in and user preset SHALL declare a `ThemeKind` (`layout`, `color`, or `compound`), defaulting omitted user-preset `kind` fields to `compound` and permitting `color` presets to omit `lines`. Default kind-aware preset application SHALL update layout/structural globals for `layout` presets while preserving active colors, update palette/color globals for `color` presets while preserving lines/title and structural globals, and update both for `compound` presets.

#### Scenario: Composing a layout preset after a color preset preserves the active palette
- **WHEN** a user applies a `color` preset carrying a `ThemePalette` and then applies a `layout` preset (such as `detailed`) with default apply options
- **THEN** `lines` and structural layout globals (`default_padding`, `default_separator`, `minimalist`) update to the `layout` preset while `globals.palette`, `globals.fg`, `globals.bg`, `globals.use_theme_bg`, and `globals.nerd_font` remain unchanged

#### Scenario: Applying a color preset onto a custom layout preserves lines and title without notice
- **WHEN** a user with custom `lines` and `title` applies a `color` preset with default apply options
- **THEN** `globals.palette` and color globals update from the preset, `lines`, `title`, and structural layout globals remain intact, and no `TitlePreserved` notice is emitted

#### Scenario: Loading legacy user presets without kind and color-only user presets without lines
- **WHEN** the preset catalog loads a legacy user preset omitting `"kind"` alongside a `"kind": "color"` user preset omitting `"lines"`
- **THEN** the legacy preset defaults to `ThemeKind::Compound` and the color preset loads cleanly as `ThemeKind::Color` with empty `lines` and its parsed `ThemePalette`

### Requirement: Per-widget semantic color palette and terminal-transparent background control
`GlobalConfig` SHALL support an optional `ThemePalette` (`fg`, `bg`, `surface`, `surface_alt`, `muted`, `separator`, `info`, `success`, `warning`, `critical`, `categories`, and `widgets`) and a `use_theme_bg` boolean defaulting to `false` under `schemaVersion: 1`, so color themes supply both outer bar canvas (`bg`) and elevated capsule fills (`surface`, `surface_alt`) while terminals default to transparent outer bars until opted in.

#### Scenario: Preserving terminal transparency by default and enabling theme surface background on opt-in
- **WHEN** a configuration with `globals.palette` containing `bg: Some("#1f1f28")` renders with default `globals.use_theme_bg == false` versus `globals.use_theme_bg == true`
- **THEN** `use_theme_bg == false` omits `palette.bg` from widget and separator backgrounds (preserving terminal transparency unless explicit `instance.bg`, `globals.bg`, or active capsule surface fill applies), whereas `use_theme_bg == true` applies `palette.bg` across the outer bar canvas and separators

#### Scenario: Round-tripping GlobalConfig with palette, use_theme_bg, and nerd_font under schemaVersion 1
- **WHEN** a `Config` specifying `globals.palette` (including `surface` and `surface_alt`), `globals.use_theme_bg`, and `globals.nerd_font` is serialized, exported via `export_portable`, and deserialized back alongside legacy `schemaVersion: 1` configs omitting those keys
- **THEN** all fields round-trip losslessly under `schemaVersion: 1` and legacy configs deserialize cleanly with `palette: None` (or `surface: None`, `surface_alt: None`), `use_theme_bg: false`, and `nerd_font: NerdFontMode::Auto`

#### Scenario: Verifying surface and surface_alt contrast across all 16 built-in Color palettes
- **WHEN** all 16 built-in `ThemeKind::Color` palettes are inspected for `bg`, `surface`, and `surface_alt`
- **THEN** every palette defines distinct RGB `bg`, `surface`, and `surface_alt` colors, `palette.fg` meets at least `4.5:1` WCAG contrast against both `surface` and `surface_alt`, and all severity and widget accent tokens meet at least `3.0:1` WCAG contrast against both `surface` and `surface_alt`

### Requirement: Severity-aware and role-aware palette style cascade
Status-line style resolution SHALL apply `ThemePalette` below explicit `WidgetInstance` overrides, `inherit_colors`, and `OutputSpan.fg_hint`, and above `globals.fg`/`globals.bg`, routing `Muted` and `Paren` spans to `palette.muted`, `Label` spans to `palette.muted` before widget/category accents, and `Icon`/`Value`/`Normal` spans to non-`Normal` segment severity before widget ID, category ID, and base `palette.fg`.

#### Scenario: Resolving widget accents, muted labels/parens, severity escalation, and explicit overrides
- **WHEN** `cwd`, `context_window` (normal vs. critical severity), and a widget with explicit `instance.fg` render under an active `ThemePalette`
- **THEN** `cwd` adopts its widget or `workspace_host` category color, `context_window` renders its `ctx` label and parens with `palette.muted` while its value shifts to `palette.critical` on critical severity, default separators use `palette.separator`, and explicit `instance.fg` overrides the palette

### Requirement: Universal Nerd Font mode with cached OS detection and deterministic test pinning
The system SHALL expose `NerdFontMode` (`auto` default, `on`, `off`) on `GlobalConfig`, resolve `auto` via an `AGY_STATUSLINE_NERD_FONT` environment override or a bounded, process-cached filename scan across standard macOS, Linux/BSD, and Windows font directories without spawning external subprocesses, and pin pure `RenderOptions::default()` and `CliEnv::default()` harnesses to deterministic `false` resolution with zero filesystem I/O.

#### Scenario: Resolving NerdFontMode across explicit overrides, env escape hatch, OS font scan, and pure test defaults
- **WHEN** Nerd Font resolution evaluates `RenderOptions::default()`, explicit `nerd_font_override`, `NerdFontMode::On`, `NerdFontMode::Off`, `AGY_STATUSLINE_NERD_FONT=1`, and an injected mock font directory containing `JetBrainsMonoNerdFont-Regular.ttf`
- **THEN** `RenderOptions::default()` resolves `Auto` to `false` without touching host font directories, explicit `On`/`Off` and `nerd_font_override` override detection, `AGY_STATUSLINE_NERD_FONT` overrides the OS scan, and the directory scanner detects Nerd Font filenames within its bounded traversal

### Requirement: Canonical built-in Nerd Font widget icons with explicit empty-string suppression and window-title safeguard
All 33 built-in widgets SHALL expose `default_nerd_icon` using Nerd Fonts v3 BMP PUA codepoints across the 28 icon-bearing widgets (`None` on `context_bar` and pure layout widgets), treat explicit `options.icon = ""` as suppression versus omitted fallback when Nerd Font is active and non-raw, hide `agent_state`'s ASCII indicator when its icon emits, disable automatic Nerd Font icons in `--title`, and enrich `ICON_OPTION` presets.

#### Scenario: Rendering default, overridden, suppressed, raw, and window-title Nerd Font icons
- **WHEN** built-in widgets (including `agent_state`, `cwd`, `git_status`, `quota`, `context_bar`, and `custom_text`) render with Nerd Font active under omitted `options.icon`, `options.icon = ""`, custom `options.icon`, `raw = true`, and `--title` rendering
- **THEN** omitted `options.icon` emits each icon-bearing widget's canonical BMP Nerd Font icon (suppressing `agent_state`'s ASCII indicator when `show_indicator` is not explicitly set), `options.icon = ""` suppresses the icon, custom `options.icon` overrides it, `raw = true` suppresses all icons, `context_bar` and pure layout widgets emit no automatic icon, and `--title` omits automatic Nerd Font icons

### Requirement: Wave 2 three-phase atomic decomposition
The Wave 2 investigation SHALL decompose implementation into three sequential, independently verifiable Tier 3 phase handoffs carrying the full parent wave prefix: `epic-2-workbench-themes-wave-2-phase-1-theme-schema-and-preset-composition`, `epic-2-workbench-themes-wave-2-phase-2-palette-style-cascade`, and `epic-2-workbench-themes-wave-2-phase-3-nerd-font-detection-and-widget-icons`.

#### Scenario: Verifying Wave 2 phase handoff scaffolding
- **WHEN** Wave 2 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase changes exist under `openspec/changes/` with `proposal` done, `isPlanningComplete: false`, and concrete file/test verification scopes tied back to `epic-2-workbench-themes-wave-2-nerd-font-and-palettes`

### Requirement: VisualGlobals propagation of caps, center_mode, and cap colors across ThemeKind presets
`VisualGlobals` SHALL include `start_cap`, `end_cap`, `center_mode`, `capsule_fill`, `cap_join`, `start_cap_fg`, and `end_cap_fg`, applying structural geometry (`start_cap`, `end_cap`, `center_mode`, `capsule_fill`, `cap_join`) in `ThemeKind::Layout`, color/palette fields (including `surface`, `surface_alt`, `start_cap_fg`, `end_cap_fg`) in `ThemeKind::Color`, and both in `ThemeKind::Compound` while preserving terminal preferences (`use_theme_bg`, `nerd_font`, `color_level`, `number_format`).

#### Scenario: Orthogonal Layout and Color preset composition preserves caps and cap colors
- **WHEN** a `ThemeKind::Layout` preset with `start_cap`, `end_cap`, `center_mode`, `capsule_fill`, and `cap_join` is applied alongside a `ThemeKind::Color` preset with `palette` (including `surface` and `surface_alt`) and cap color overrides
- **THEN** applying the `Layout` preset updates `start_cap`, `end_cap`, `center_mode`, `capsule_fill`, and `cap_join` without clobbering active colors, and applying the `Color` preset updates `palette` (including `surface` and `surface_alt`) and cap color overrides without clobbering active caps, `capsule_fill`, `cap_join`, or `center_mode`
