# Proposal

## Why

Even when the user enables Nerd Font mode for status bars, the Workbench TUI itself remains strictly ASCII and neither `[Settings]` nor `[Welcome]` exposes `nerd_font` (`Auto | On | Off`) or `use_theme_bg` (`Transparent | Solid`) toggles. Phase 2 introduces a centralized, strictly 1-cell-wide BMP PUA `TuiIcons` table and wires Nerd Font chrome and `Nerd Font` / `Theme BG` settings across the workbench.

## What Changes

- Create `src/tui/icons.rs` (exported from `src/tui/mod.rs`):
  - Implement `TuiIcons::for_nerd_font(enabled: bool)` supplying strictly 1-cell BMP PUA glyphs (`U+E000`–`U+F8FF`) for tabs, search, checkboxes, palette swatches, pointer, and host status badges when active, with clean ASCII fallbacks when `false`.
  - Add unit tests asserting `display_width_plain(glyph) == 1` for every Nerd Font glyph and clean ASCII parity when disabled.
- Add `WorkbenchApp::resolved_nerd_font(&self) -> bool` (evaluating `effective_preview_config().globals.nerd_font` against `self.render_options`, keeping `RenderOptions::default()` deterministically `false` in headless tests unless explicitly enabled).
- Wire `TuiIcons` across `src/tui/chrome.rs`, `src/tui/gallery.rs`, `src/tui/inspector.rs`, `src/tui/host_tab.rs`, `src/tui/settings.rs`, `src/tui/welcome.rs`, and `src/tui/themes.rs` (ensuring layout hit-test widths account cleanly for active icon prefixes).
- Expose `SettingsRow::GlobalNerdFont` (`Auto | On | Off`) and `SettingsRow::GlobalUseThemeBg` (`Transparent | Solid`) in `src/tui/settings.rs` with immediate live preview and undo/redo, and add a `Nerd Font` selector row in `src/tui/welcome.rs`.
- Add/update tests in `src/tui/icons.rs` and `tests/tui_settings_window.rs` (plus `tests/tui_welcome_themes_host_dialogs.rs` if Welcome row indices shift).

## Capabilities

### New Capabilities
- None.

### Modified Capabilities
- `tui-decluttered-chrome-and-theme-browser`: Centralized 1-cell BMP PUA Nerd Font TUI chrome with ASCII fallback.
- `tui-settings-window`: Add `nerd_font` (`Auto | On | Off`) and `use_theme_bg` (`Transparent | Solid`) controls to the `E9` Global Styling section.

## Impact

- **Parent Wave:** `openspec/changes/epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux/`
- **Depends on:** `epic-2-workbench-themes-wave-4-phase-1-chrome-and-preview-dock`.
- **Consumed by:** `epic-2-workbench-themes-wave-4-phase-3-themes-browser-and-e2e`.
- **Files:** `src/tui/icons.rs` (new), `src/tui/mod.rs`, `src/tui/app.rs`, `src/tui/chrome.rs`, `src/tui/gallery.rs`, `src/tui/inspector.rs`, `src/tui/host_tab.rs`, `src/tui/settings.rs`, `src/tui/welcome.rs`, `tests/tui_settings_window.rs`, `tests/tui_welcome_themes_host_dialogs.rs`.
