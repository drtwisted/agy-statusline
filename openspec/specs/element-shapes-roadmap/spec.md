# element-shapes-roadmap Specification

## Purpose

Defines the end-to-end Epic 6 Element Shapes architecture and three-wave cascade contract covering capsule surfaces, separator gap isolation, paired/cutout/chained Powerline geometries, the shared cap-shape recipe catalog, surface-backed presets, CLI cap controls, and Option A rounded TUI Cap Style UX.

## Requirements

### Requirement: Capsule surface token and tri-state capsule fill mode
`ThemePalette` SHALL support an optional `surface` color token (populated across all 16 built-in Color palettes), and `GlobalConfig` / `VisualGlobals` SHALL support `capsule_fill` (`auto` default, `on`, `off`) under `schemaVersion: 1`. Under `auto`, solid-capped elements without an explicit background fill with the resolved capsule surface (`palette.surface` or neutral fallback); `on` always fills elements and `off` suppresses automatic filling.

#### Scenario: Adding solid caps to any layout or widget forms a complete capsule under auto fill
- **WHEN** a layout with widgets omitting `instance.bg` sets solid caps under default `capsule_fill: "auto"` with any built-in Color palette or no palette
- **THEN** every surviving content element (including newly added widgets) renders with a cohesive surface fill distinct from `outer_bar_bg` while `capsule_fill: "off"` suppresses automatic surface filling and `capsule_fill: "on"` fills elements even without solid caps

### Requirement: Clean separation between element surface, outer bar canvas, and inter-element gaps
Status-line style resolution SHALL keep inter-element separators and flex-spacer gaps on `outer_bar_bg` (`palette.bg` when `use_theme_bg` is enabled, else transparent) so element surface backgrounds (`globals.bg` or `palette.surface`) never bleed into the gaps between capped elements, and explicit element background overrides SHALL remain effective even when `use_theme_bg` is enabled.

#### Scenario: Element surface never smears across separators under transparent or themed bar surfaces
- **WHEN** a capped layout renders adjacent elements separated by `" "` under `use_theme_bg: false` and `use_theme_bg: true` with an active palette or explicit global element background
- **THEN** each element body and its auto-blended caps form a self-contained shape against `outer_bar_bg`, and the inter-element separator renders on `outer_bar_bg` without carrying the element surface fill

### Requirement: Pair, single-symbol cutout, and seamless chained Powerline cap geometries
The rendering engine SHALL support paired caps, single-symbol shapes (auto-mirrored pairs, single-sided accents on filled bodies, and inward cutout caps inverting `fg = outer_bar_bg, bg = widget.bg` for ribbons and parallelograms), and seamless chained Powerline transitions (`fg = left.bg, bg = right.bg`) between zero-gap adjacent elements, with deterministic `center_mode` and Nerd Font Off PUA-free parity (zero `U+E000..=U+F8FF` codepoints).

#### Scenario: Single directional symbol forms a clean cutout ribbon and adjacent elements chain seamlessly
- **WHEN** a layout uses a single directional Powerline glyph (such as `U+E0B0` or `U+E0B8`) for standalone cutout ribbons versus zero-gap chained Powerline segments under Nerd Font On and Off
- **THEN** standalone elements invert the inward cap (`fg = outer_bar_bg, bg = widget.bg`) so the left and right edges form a unified chevron/parallelogram shape, chained segments join cleanly with `fg = left.bg` on `bg = right.bg`, and Nerd Font Off degrades deterministically with zero BMP PUA codepoints

### Requirement: Reusable cap shape catalog, surface-backed presets, CLI shortcut, and share parity
`agy-statusline` SHALL provide a shared catalog of curated Cap Pair and Single-Symbol shape recipes, refactor built-in `pilled` and Powerline presets to use `palette.surface` + `capsule_fill` instead of hardcoded per-widget `bg` stamping so any `Color` theme composes orthogonally with capped `Layout` presets, expose a CLI command to apply or inspect element cap shapes, and round-trip all new schema fields losslessly through `.json` and `agyt1z:` theme sharing.

#### Scenario: Composing any Color theme onto a pilled layout updates capsule surfaces dynamically
- **WHEN** a user applies a `pilled` or capped `Layout` preset and switches between different built-in `Color` themes (or adds a new widget) via CLI or TUI, then exports and re-imports via `agyt1z:`
- **THEN** every element's capsule surface adapts to the active palette's `surface` token automatically without stale hardcoded widget backgrounds, and the exported/imported theme reproduces the exact shape configuration

### Requirement: Option A rounded TUI Cap Style selector with live preview and responsive parity
The workbench TUI SHALL provide an Element Shape / Cap Style selector and `Capsule Fill` (`Auto | On | Off`) control in Settings using Option A rounded `╭─╮╰─╯` chrome (zero square-bracket chrome, tight `label + 2` `cap_bg` pills, right-capped `lift_selected_row_contrast` rows, split-edge `·` leaders), staging previews via `effective_preview_config` with single-undo commits and PUA-free Nerd Font Off / hit-rect parity across `160x45`..`40x12`.

#### Scenario: Selecting a cap pair or single-symbol shape in TUI Settings updates live preview and undoes cleanly
- **WHEN** a user selects a Cap Pair or Single-Symbol shape in TUI Settings across `(160, 45)`..`(40, 12)` under Nerd Font On and Off, previews it, applies it, and presses Undo (`Ctrl+Z`)
- **THEN** Settings renders with Option A rounded chrome, aligned hit rects, and zero BMP PUA codepoints when Nerd Font is Off, `[4] Live Preview` reflects the complete element shapes immediately without mutating config during preview, and confirming records a single undoable mutation while keeping fine-grained `Start Cap` / `End Cap` / `Center Mode` overrides accessible

### Requirement: Three-tier Epic-to-Wave-to-Phase cascade convention
This epic (`epic-6-element-shapes`) SHALL decompose into three dependency-ordered Tier 2 Wave Investigation changes (`epic-6-element-shapes-wave-1-surface-and-shape-engine`, `epic-6-element-shapes-wave-2-cap-presets-and-cli`, and `epic-6-element-shapes-wave-3-tui-cap-style-ux`), each scaffolding proposal-only Tier 3 Phase handoffs strictly named `epic-6-element-shapes-wave-<W>-phase-<P>-<phase-slug>` just-in-time before execution via `apply-wave`.

#### Scenario: Verifying Tier 1 wave handoff scaffolding
- **WHEN** Tier 1 planning for `epic-6-element-shapes` completes
- **THEN** all three proposal-only Tier 2 wave handoff changes exist under `openspec/changes/` and appear in `openspec list` without premature `specs/`, `design.md`, `tasks.md`, or `*-phase-*` directories
