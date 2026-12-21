# Proposal

## Why

Even with rich themes and Nerd Font widgets, the Workbench TUI currently cramps four colliding header rows at the top of the terminal, leaves the TUI interface itself strictly ASCII even when the user has a Nerd Font installed, and lacks a 3-kind (`Layout`, `Color`, `Compound`) browser in `[Themes]`. Wave 4 completes Epic 2 by decluttering the top chrome while keeping `[1]`–`[4]` numeric prefixes, enhancing TUI chrome with Nerd Font UI glyphs, and delivering a fast, kind-aware `[Themes]` and Settings/Welcome experience.

## What Changes

- Investigate and specify Wave 4 of `epic-2-workbench-themes` covering top-chrome decluttering, `[4] Live Preview` consolidation, Nerd Font TUI chrome polish, and 3-kind `[Themes]` UX:
  - Collapse top chrome (`src/tui/layout.rs`, `src/tui/chrome.rs`) into a single `[1]` navigation row (app/dirty indicator, clean tab pills for `Status Line`, `Window Title`, `Themes`, `Host`, and right-aligned `Settings`), preserve `[1]`, `[2]`, `[3]`, `[4]` numeric focus prefixes on all four sections, and remove debug breakpoint suffixes like `(Wide 3-col)` from `[2]`/`[3]` pane borders.
  - Consolidate preview controls and outputs inside `[4] Live Preview`: compact `Mock: < Scenario >` cycle selector (keyboard + mouse), `[PREVIEW: <name>]` badge, contextual/toggleable `Title:` preview row, and live status bar lines with line action controls.
  - Upgrade TUI Workbench chrome (`chrome.rs`, `gallery.rs`, `themes.rs`, `inspector.rs`, `settings.rs`, `welcome.rs`, `host.rs`) to render crisp Nerd Font UI icons/swatches/indicators when Nerd Font mode is active, with clean ASCII/Unicode fallback when off, and expose `Nerd Font: < Auto | On | Off >` in Welcome and Settings.
  - Redesign `[Themes]` (`src/tui/themes.rs`) with `Layout | Color | Compound | All` kind filter tabs, inline color palette swatches, terminal-bg toggle, smart default apply behavior per `ThemeKind`, and updated Welcome starter layout/color selection.
- **Handoff Output:** Atomic Tier 3 Phase changes named `epic-2-workbench-themes-wave-4-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `tui-decluttered-chrome-and-theme-browser`: Wave-level contract for the 1-row `[1]` top navigation bar, `[4] Live Preview` consolidation (Mock, preview badge, Title preview), Nerd Font-aware TUI chrome, and 3-kind `[Themes]` browser UX.

### Modified Capabilities
- `tui-shell-state-and-layout`: Replace the 3-row top header (`title_bar` + 2-row `top_strip`) with a 1-row `[1]` navigation header and consolidated `[4] Live Preview` dock while preserving `[1]`–`[4]` section focus and `40x12` responsive breakpoints.
- `tui-welcome-themes-host-and-dialogs`: Upgrade `[Themes]` with `Layout` / `Color` / `Compound` filtering, inline swatches, kind-aware live preview/apply, and expose Nerd Font + starter theme choices in Welcome.
- `tui-settings-window`: Add `Nerd Font` (`auto | on | off`) and theme background preference controls to the Settings window.
- `tui-e2e-verification`: Update responsive viewport matrix, hit-test geometry, and E2E workflow tests for the 1-row `[1]` header, `[4] Live Preview` controls, and 3-kind `[Themes]` tab.

## Impact

- **Parent Epic:** `openspec/changes/epic-2-workbench-themes/`
- **Depends on:** `epic-2-workbench-themes-wave-1-quota-and-models`, `epic-2-workbench-themes-wave-2-nerd-font-and-palettes`, and `epic-2-workbench-themes-wave-3-color-theme-catalog`.
- **Consumed by:** End users of the interactive `agy-statusline` TUI workbench and final Epic 2 archive verification.
- **Open Questions to Investigate:**
  1. How should `[4] Live Preview` adapt its header controls (`Mock: < Working >`, `[PREVIEW: ...]`, `+Line -Line Clone Clear`) and optional `Title:` preview row across narrow (`70..99`) and compact (`40..69`, `height == 12`) viewports without overlapping rects or starving `[2]` Main Pane below 3 inner rows?
  2. How should clicking/interacting with the `Title:` preview row inside `[4] Live Preview` behave relative to the dedicated `Window Title Strip` inside `[2] Window Title`, and when should the `Title:` preview row auto-show vs. collapse?
  3. What exact keyboard shortcuts and mouse hit targets should switch `ThemeKind` filter tabs (`Layout`, `Color`, `Compound`, `All`) and toggle terminal-transparent background inside `[Themes]` without conflicting with existing vim `hjkl`, `1`–`4` section focus, or scope cycling?
  4. Which exact Nerd Font UI glyphs (tabs, search, checkboxes, color swatches, status badges) give the cleanest visual hierarchy in Ratatui while remaining strictly 1-cell wide across iTerm2, Kitty, WezTerm, Ghostty, and Alacritty?
