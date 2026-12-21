# Proposal

## Why

With 26 built-in themes (`6 Layout`, `16 Color`, `4 Compound`), the flat `[Themes]` list needs kind filtering, inline color palette swatches, and a live transparent-vs-solid background toggle so users can compose Layout and Color themes effortlessly. Phase 3 upgrades `[Themes]` and `[Welcome]` starter choices and closes Wave 4 with full responsive viewport and E2E verification.

## What Changes

- Upgrade `src/tui/themes.rs` and `src/tui/app.rs` (`ThemesState`):
  - Add `ThemeFilterKind` (`All`, `Layout`, `Color`, `Compound`) rendered as clickable `[All (N)] [Layout (N)] [Color (N)] [Compound (N)]` filter tabs cycled via `f` / `F` (preserving `h`/`l`/`Left`/`Right`/`s` for apply scope).
  - Add inline 5-dot color swatches (`● ● ● ● ●` / ASCII fallback) colored via the theme's `ThemePalette` (`fg`, `cwd`/`info`, `git_status`/`success`, `model`/`warning`, `quota`/`critical`) beside every `Color` and `Compound` preset row, plus expanded palette swatch details in `[3] Theme Details`.
  - Add a clickable `[BG: Transparent]` / `[BG: Solid]` live toggle pill (hotkey `b`) toggling `app.config.globals.use_theme_bg` via undoable `mutate_config` and refreshing staged previews immediately.
  - Display crisp `[Layout]` / `[Color]` / `[Compound]` kind badges and ensure kind-aware default apply emits no redundant `TitlePreserved` notice on `Color` presets.
- Enhance `src/tui/welcome.rs` so users can independently pick a starter Layout preset and starter Color palette (previewed live behind Welcome) alongside `Nerd Font`.
- Update and expand `tests/tui_welcome_themes_host_dialogs.rs` and `tests/tui_e2e_workbench.rs`:
  - Verify `f`/`F` and mouse kind filtering, 5-dot swatch rendering, `b` / click `Theme BG` toggling, kind-aware apply + undo, Nerd Font on/off chrome parity, full responsive matrix (`160x45`, `120x35`, `80x24`, `60x20`, `40x12`, `36x10`), and piped-mode TUI isolation.

## Capabilities

### New Capabilities
- None.

### Modified Capabilities
- `tui-decluttered-chrome-and-theme-browser`: 3-kind `[Themes]` browser with filter tabs, inline 5-dot swatches, and live `Theme BG` toggle.
- `tui-welcome-themes-host-and-dialogs`: Kind-filtered `[Themes]` with swatches and `Theme BG` toggle, plus starter Layout/Color choices in Welcome.
- `tui-e2e-verification`: Full responsive viewport matrix (`160x45`..`36x10`) and E2E journeys covering decluttered chrome, Nerd Font TUI toggle, and 3-kind `[Themes]`.

## Impact

- **Parent Wave:** `openspec/changes/epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux/`
- **Depends on:** `epic-2-workbench-themes-wave-4-phase-2-nerd-font-tui-and-settings`.
- **Consumed by:** End users of `agy-statusline` and Wave 4 final archive.
- **Files:** `src/tui/themes.rs`, `src/tui/app.rs`, `src/tui/welcome.rs`, `src/tui/input.rs`, `tests/tui_welcome_themes_host_dialogs.rs`, `tests/tui_e2e_workbench.rs`.
