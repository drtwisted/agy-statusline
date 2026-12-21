# Spec Delta

## Purpose

Defines the Wave 4 contract for decluttering the Workbench TUI into a 1-row `[1]` navigation bar, consolidating `Mock` controls, `[PREVIEW: ...]`, and adaptive `Title:` preview inside `[4] Live Preview`, adding centralized 1-cell BMP PUA Nerd Font TUI chrome with ASCII fallback, upgrading `[Themes]` with 3-kind filtering, 5-dot color swatches, and live `Theme BG` toggle, and decomposing Wave 4 into three atomic Tier 3 phases.

## ADDED Requirements

### Requirement: Decluttered single-row top navigation bar and clean pane titles
The workbench TUI SHALL collapse top chrome to a single `[1]` navigation row (containing `[1]`, tab pills for `Status Line`, `Window Title`, `Themes`, and `Host: agy`, dirty indicator `*`, and right-aligned `[Settings]`), preserve `[1]`–`[4]` numeric focus prefixes across all four sections, and remove debug breakpoint suffixes like `(Wide Split (3-col))` from `[2]` and `[3]` borders.

#### Scenario: Rendering single-row top navigation and clean section borders
- **WHEN** the workbench renders at `160x45`, `120x35`, `80x24`, `60x20`, or `40x12`
- **THEN** Row 0 contains the `[1]` navigation bar with tabs, dirty indicator when modified, and `[Settings]`, Row 1 begins `[2]` Main Pane (or the optional `F8` degraded banner), `[1]`–`[4]` prefixes remain visible, and `[2]`/`[3]` pane titles omit debug breakpoint suffixes

### Requirement: Consolidated Live Preview dock with compact Mock cycle selector and adaptive Title row
The `[4] Live Preview` dock SHALL host a compact clickable `Mock: < Scenario >` cycle selector (compacting cleanly on narrow/compact widths so hit rects never overlap), `[PREVIEW: ...]` / interaction badges, line action controls, live status bar lines, and an adaptive clickable `Title:` preview row that auto-shows when `height >= 16` and auto-collapses below `16` rows unless `Window Title` is active, guaranteeing `[2]` retains at least 3 rows even at `40x12`.

#### Scenario: Cycling mocks and adapting the Title preview row across terminal sizes
- **WHEN** the user clicks `<` or `>` on `Mock: < Scenario >` inside `[4]` (or presses `m`/`M`) and renders across `160x45`, `80x24`, `40x16`, and `40x12`
- **THEN** both the `Title:` row and status lines re-render immediately for the new scenario, `Title:` renders inside `[4]` at `height >= 16` (preserving click-to-inspect spans) and collapses cleanly below `16` rows on non-`Window Title` tabs, no header hit targets overlap, and `[2]` maintains at least 3 rows at `40x12`

### Requirement: Centralized 1-cell BMP PUA Nerd Font TUI chrome with Settings and Welcome controls
The TUI SHALL provide a centralized `TuiIcons` table using strictly 1-cell BMP Private Use Area glyphs (`U+E000`–`U+F8FF`) across tabs, search, checkboxes, color swatches, and host status badges when resolved Nerd Font mode is active (falling back to plain ASCII when `off`), and expose `Nerd Font` (`Auto | On | Off`) and `Theme BG` (`Transparent | Solid`) controls in `[Settings]` and `[Welcome]`.

#### Scenario: Rendering Nerd Font versus ASCII TUI chrome and toggling controls in Settings and Welcome
- **WHEN** the workbench renders with resolved Nerd Font `false` versus `true` and the user adjusts `Nerd Font` and `Theme BG` in `[Settings]` or `[Welcome]`
- **THEN** resolved `false` renders clean ASCII chrome with deterministic layout widths, resolved `true` renders strictly 1-cell BMP PUA icons with zero border drift, and Settings/Welcome edits immediately update `config.globals.nerd_font` and `config.globals.use_theme_bg` with undo support

### Requirement: Three-kind Themes browser with swatches, filter tabs, and live Theme BG toggle
The `[Themes]` tab SHALL provide clickable `[All]`, `[Layout]`, `[Color]`, and `[Compound]` filter tabs cycled via `f`/`F` (preserving `h`/`l`/`Left`/`Right`/`s` for apply scope), inline 5-dot palette swatches beside `Color` and `Compound` presets, a live `Theme BG` (`Transparent | Solid`) toggle via `b` or click, kind-aware default apply behavior, and starter Layout/Color choices in Welcome.

#### Scenario: Filtering by ThemeKind, viewing swatches, toggling Theme BG, and applying themes
- **WHEN** the user opens `[Themes]`, cycles kind filters via `f`/`F` or clicks filter tabs, toggles `Theme BG` via `b` or click, previews a `Color` preset with 5-dot swatches, and presses `Enter`
- **THEN** the list filters to matching `ThemeKind` presets with accurate counts, inline 5-dot swatches render authentic palette colors, `b` toggles `config.globals.use_theme_bg` live in `[4]`, and applying a `Color` preset updates colors cleanly without emitting a `TitlePreserved` notice

### Requirement: Wave 4 three-phase atomic decomposition
The Wave 4 investigation SHALL decompose implementation into three sequential, independently verifiable Tier 3 phase handoffs carrying the full parent wave prefix: `epic-2-workbench-themes-wave-4-phase-1-chrome-and-preview-dock`, `epic-2-workbench-themes-wave-4-phase-2-nerd-font-tui-and-settings`, and `epic-2-workbench-themes-wave-4-phase-3-themes-browser-and-e2e`.

#### Scenario: Verifying Wave 4 phase handoff scaffolding
- **WHEN** Wave 4 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase changes exist under `openspec/changes/` with `proposal` done, `isPlanningComplete: false`, and concrete file/test verification scopes tied back to `epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux`
