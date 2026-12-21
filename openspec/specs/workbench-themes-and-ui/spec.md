# workbench-themes-and-ui Specification

## Purpose

Defines the three-kind theme composition model (`layout`, `color`, `compound`) with per-widget semantic color palettes, universal Nerd Font detection and icon rendering across status lines and TUI chrome, decluttered `[1]`–`[4]` workbench layout, Google Gemini Neon/Carbon/Helium examples, multi-instance quota and hook safeguards, and the `epic-2-workbench-themes` cascade contract.

## Requirements

### Requirement: Decluttered top workbench chrome preserving numeric section prefixes
The interactive workbench TUI SHALL render a single-row `[1]` top navigation bar while preserving `[1]`–`[4]` numeric focus prefixes across all four focusable sections, omitting debug breakpoint text from pane titles, and grouping Mock scenario cycling, staged preview badges, and Window Title preview inside the `[4]` Live Preview dock.

#### Scenario: Rendering workbench chrome across sections
- **WHEN** the interactive workbench renders at or above the minimum viewport (`40x12`)
- **THEN** `[1]` renders as a single top navigation row with tab selection and Settings access, `[2]` and `[3]` render without debug column-breakpoint suffixes, and `[4]` houses the Live Preview lines alongside Mock scenario controls, staged preview status, and Window Title preview

### Requirement: Orthogonal three-kind theme taxonomy and non-destructive composition
Every built-in and user preset SHALL declare or default to a theme kind (`layout`, `color`, or `compound`). Applying a `layout` theme SHALL update widget arrangement and structural globals while preserving the active color palette; applying a `color` theme SHALL update the color palette while preserving widget arrangement; and applying a `compound` theme SHALL update both.

#### Scenario: Composing a layout theme with an active color theme
- **WHEN** a user applies a `color` theme (such as `kanagawa-wave`) and subsequently applies a `layout` theme (such as `detailed`)
- **THEN** the two-line `detailed` widget arrangement replaces the status lines while the `kanagawa-wave` palette remains active across all rendered widgets

#### Scenario: Applying a color theme onto a custom widget layout
- **WHEN** a user with a custom multi-widget status line applies a `color` theme and then adds another widget from the Gallery
- **THEN** existing widget slots remain intact and both existing and newly placed widgets automatically render with the active color theme's palette

### Requirement: Per-widget semantic color palette resolution
The configuration schema and style cascade SHALL support an optional semantic color palette that assigns base foreground/background, muted, separator, severity (`info`, `success`, `warning`, `critical`), and per-category or per-widget accent colors, while allowing explicit per-instance widget color overrides to take precedence.

#### Scenario: Distinct widget accents and severity overrides under an active color palette
- **WHEN** a status line renders multiple widget types (such as directory, git status, model, context, and quota) under an active color palette without per-instance `fg` overrides
- **THEN** each widget resolves its designated widget or category palette color in normal state, shifts to the palette's warning or critical color when widget severity escalates, and honors any explicit per-instance `fg` or `bg` override first

### Requirement: Universal Nerd Font capability across widgets, themes, and TUI chrome
The system SHALL provide global Nerd Font support (`auto`, `on`, or `off`) backed by local OS font-directory detection and an explicit user preference. When active, built-in widgets SHALL render canonical default Nerd Font icons across all themes unless suppressed by `raw`/`minimalist` or overridden per widget, and TUI chrome SHALL use Nerd Font UI glyphs with clean ASCII/Unicode fallback when inactive.

#### Scenario: Enabling Nerd Font enriches any layout or color theme and TUI chrome
- **WHEN** Nerd Font mode resolves to active (via `auto` detection or explicit `on`) on any layout, color, or compound theme
- **THEN** non-raw widgets without an explicit empty icon override emit their canonical Nerd Font icons and TUI chrome renders Nerd Font UI indicators, whereas `off` renders clean ASCII/Unicode fallbacks without broken private-use glyphs

### Requirement: Curated Linux and developer community color theme catalog
The built-in catalog SHALL ship a curated set of popular Linux and developer community `color` themes—including **Kanagawa Wave**, **Kanagawa Dragon**, and **Kanagawa Lotus** alongside Catppuccin, Tokyo Night, Gruvbox, Rose Pine, Nord, Dracula, Everforest, and One Dark—plus `layout` presets and `compound` showcase presets that downsample cleanly across Truecolor, ANSI 256, and Basic 16 terminals.

#### Scenario: Browsing and previewing Kanagawa variations in the Themes tab
- **WHEN** a user opens the `[Themes]` tab and filters by `Color` themes
- **THEN** `kanagawa-wave`, `kanagawa-dragon`, and `kanagawa-lotus` appear alongside the community color themes, stage live per-widget previews on selection/hover, and render valid ANSI output at every color level

### Requirement: Google Gemini Neon, Carbon, and Helium mock scenarios and model effort deduplication
Built-in mock scenarios and user-facing preview examples SHALL showcase Google's **Gemini Neon**, **Gemini Carbon**, and **Gemini Helium** models rather than Anthropic Claude or legacy Gemini 2.5 models, and the model widget SHALL avoid duplicating trailing effort tags when the model display name already embeds the same effort suffix.

#### Scenario: Rendering mock scenarios and live model names with embedded effort
- **WHEN** the TUI or CLI `preview` renders built-in `MockScenario` states or a live payload whose `display_name` is `"Gemini Carbon (Medium)"` with `effort: "medium"`
- **THEN** mock scenarios display Gemini Neon, Carbon, and Helium models and the model widget emits `"Gemini Carbon (Medium)"` once without appending a duplicate `"(medium)"`

### Requirement: Multi-instance 5-hour and weekly quota isolation and stale hook diagnostics
Multi-instance `quota` configurations pairing `window: "5h"` and `window: "weekly"` SHALL never fall back to rendering a weekly (`>5h` reset) bucket inside the `5h` widget across hyphenated, underscored, bare, or metadata-tagged quota payloads, and host diagnostics SHALL warn when an installed `agy` hook binary is stale or mismatched relative to the running executable.

#### Scenario: Side-by-side 5h and weekly quota instances and stale hook check
- **WHEN** a status line contains one `quota` widget with `window: "5h"` and a second with `window: "weekly"`
- **THEN** the `5h` instance renders only a 5-hour bucket (or hides if absent rather than displaying the weekly bucket), the `weekly` instance renders the weekly bucket, and `[Host: agy]` / `doctor` flags any version mismatch on the installed hook binary

### Requirement: Backward-compatible schemaVersion 1 persistence and three-tier wave cascade
All `epic-2-workbench-themes` schema additions SHALL remain backward-compatible with existing `schemaVersion: 1` configurations and presets, and the epic SHALL decompose into four proposal-only Tier 2 Wave Investigation handoffs (`epic-2-workbench-themes-wave-1-quota-and-models` through `epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux`) whose Tier 3 phases follow `epic-2-workbench-themes-wave-<W>-phase-<P>-<phase-slug>`.

#### Scenario: Verifying Tier 1 epic and Tier 2 wave handoff scaffolding
- **WHEN** Tier 1 planning for `epic-2-workbench-themes` completes and existing `schemaVersion: 1` configs are loaded
- **THEN** existing configs deserialize without breaking, `epic-2-workbench-themes` passes strict OpenSpec and decision validation, all four wave handoffs exist with `proposal.md` only (`isPlanningComplete: false`), and no `*-phase-*` directories exist yet
