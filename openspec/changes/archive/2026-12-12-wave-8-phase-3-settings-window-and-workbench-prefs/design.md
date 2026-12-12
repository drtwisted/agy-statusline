# Design

## Context

See `proposal.md` for motivation and scope, and `openspec/changes/wave-8-interactive-workbench-tui/design.md` (Decisions 4 & 6) for the overarching Wave 8 architecture.

Phases 1 and 2 have already delivered:
- `WorkbenchPrefs` (`welcome_dismissed`, `drag_and_drop`, `hover_feedback`) with `from_config` / `write_to_config`, `WorkbenchApp::prefs()` / `set_prefs()`, and `export_portable()` stripping root `_local`.
- `GlobalConfig` (`default_padding: PaddingSpec`, `default_separator: Option<String>`, `inherit_colors`, `global_bold`, `minimalist`, `fg`, `bg`, `color_level: ColorLevel`, `number_format: NumberFormatConfig`).
- `WorkbenchLayout::settings_button_rect` already positioned on `top_strip_row1` with `[Settings]` rendered in `src/tui/chrome.rs`.
- `ColorPickerMode` (`Basic16`, `Ansi256`, `TruecolorHex`), `BASIC_COLORS`, and `parse_hex_color` in `src/tui/inspector.rs`.
- Bounded depth-100 `HistoryStack`, `WorkbenchApp::mutate_config`, `TextCapture`, and deterministic headless `run_headless_events` testing via `TestBackend`.

Phase 3 adds the dedicated `src/tui/settings.rs` module and wires it cleanly into `WorkbenchApp`, `input.rs`, `chrome.rs`, and `mod.rs`.

## Goals / Non-Goals

**Goals:**
- Provide a self-contained, scrollable Settings modal (`src/tui/settings.rs`) covering `_local.workbench` preferences, all `E9` `GlobalConfig` fields, and read-only v2 global slots (`E4`, `E8`).
- Keep the Bottom Status Line preview visible below the Settings window so every `E9` edit gives immediate visual feedback.
- Reuse Phase 2's `ColorPickerMode`, `BASIC_COLORS`, `parse_hex_color`, and `color_spec_to_ratatui` conventions for global `fg` and `bg` editing.
- Maintain strict keyboard/mouse parity, modal focus trapping, text-capture hotkey suppression, and zero-panic responsive rendering across all breakpoints.

**Non-Goals:**
- Implementing the Welcome startup window, `[Themes]` tab, `[Host: agy]` tab, Import/Export modal, `F8` corrupt-save modal, dirty quit guard, or `?` Help overlay (all belong to Phase 4).
- Persisting non-boolean settings outside `Config.extra["_local"]["workbench"]` or adding any new external crate dependencies.

## Decisions

### Decision 1: Modal Geometry Anchored Inside `layout.middle_area`
- **Choice:** Render the Settings window centered inside `layout.middle_area` (clamped with safe margins, full width on compact `<70` viewports and up to `~78` cols on wider terminals) using Ratatui `Clear` + bordered `Block`, leaving `title_bar`, `top_strip`, `bottom_bar`, and `footer` untouched and visible.
- **Rationale:** Keeping `bottom_bar` visible beneath the Settings overlay satisfies the live preview requirement (`E9` edits immediately visible on the status bar) across `160x45`, `120x35`, `80x24`, and `60x20` without needing a separate embedded preview widget or hiding the real rendered lines.
- **Alternatives Considered:** Full-screen modal covering `bottom_bar` (hides live status line preview during `E9` edits); adding a fifth top tab for Settings (conflicts with parent design Decision 4 requiring a dedicated `,` / `[Settings]` window).

### Decision 2: Flat Scrollable `SettingsRow` Model Mirroring Phase 2's Inspector
- **Choice:** Model the Settings window body as a flat `Vec<SettingsRow>` with `SettingsState` (`open`, `selected_row`, `scroll_offset`, `window_rect`, `close_button_rect`, `row_rects`, `color_mode`, `hex_error`, `last_visible_rows`), reusing the same navigation, scrolling, and hit-rect patterns proven in `src/tui/inspector.rs`.
- **Row layout:**
  1. `SectionHeader("Workbench Preferences (_local.workbench)")`
  2. `PrefWelcomeDismissed` — `[x]`/`[ ]` `Don't show welcome window on startup`
  3. `PrefDragAndDrop` — `[x]`/`[ ]` `Enable experimental mouse drag-and-drop`
  4. `InfoNote("Note: Terminal drag-and-drop may be flaky in some terminals/tmux/SSH.")` (non-interactive caveat line)
  5. `PrefHoverFeedback` — `[x]`/`[ ]` `Mouse hover feedback`
  6. `SectionHeader("Global Status Line Styling (E9)")`
  7. `GlobalPaddingLeft` (`0..=16`, stepped via `h`/`l`, arrows, `-`/`+`, click)
  8. `GlobalPaddingRight` (`0..=16`, stepped via `h`/`l`, arrows, `-`/`+`, click)
  9. `GlobalDefaultSeparator` (`h`/`l` cycles presets `None`, `" | "`, `" · "`, `" / "`, `" "`, `Enter`/click opens inline text capture `TextCapture::SettingsDefaultSeparator`)
  10. `GlobalDefaultSeparatorClear` (or `Backspace`/`Delete` on separator row clears to `None`; also keep clear easy via `None` in cycle & empty submit)
  11. `GlobalColorLevel` (`Auto`, `None`, `Basic16`, `Ansi256`, `Truecolor`)
  12. `GlobalNumberFormatMode` (`Compact`, `Precise`, `Whole`)
  13. `GlobalNumberFormatDecimals` (`auto` / `0..=4`)
  14. `GlobalBold` (checkbox)
  15. `GlobalMinimalist` (checkbox)
  16. `GlobalInheritColors` (checkbox)
  17. `GlobalColorMode` (`Basic 16` / `ANSI 256` / `#RRGGBB`, cycles `settings.color_mode`)
  18. `GlobalColorValue(GlobalColorSlot::Fg)` (swatch + step in Basic16/Ansi256 or `Enter`/click for `#RRGGBB` text capture)
  19. `GlobalColorClear(GlobalColorSlot::Fg)`
  20. `GlobalColorValue(GlobalColorSlot::Bg)`
  21. `GlobalColorClear(GlobalColorSlot::Bg)`
  22. `SectionHeader("v2 Global Extension Slots (Read-only)")`
  23. `V2GlobalSlot { label: "Gradient (E4)", value: "Coming in v2 (read-only)" }`
  24. `V2GlobalSlot { label: "Powerline (E8)", value: "Coming in v2 (read-only)" }`
  25. `ActionClose` (`[Close]`, in addition to the top-right `[Close]` header button)
- **Rationale:** Flat rows with explicit `is_interactive()` checks make scrolling, `hjkl`/arrow navigation, `g`/`G` jumps, and mouse hit-testing completely uniform and deterministic across short viewports like `80x24` and `60x20`.
- **Alternatives Considered:** Two-column Settings layout (breaks at `60x20` and complicates vertical scrolling); nested focus sub-panes (adds unnecessary navigation friction).

### Decision 3: Shared Color Picker Helpers & Explicit `TextCapture` Variants
- **Choice:** Expose `step_color_value`, `format_color_display`, and `format_color_for_hex_input` from `src/tui/inspector.rs` (alongside existing `pub ColorPickerMode`, `pub BASIC_COLORS`, `pub parse_hex_color`) so `src/tui/settings.rs` reuses the exact same 16/256/truecolor stepping and hex formatting/validation logic. Add two `TextCapture` variants in `src/tui/app.rs`:
  - `TextCapture::SettingsDefaultSeparator`
  - `TextCapture::SettingsHexColor { slot: GlobalColorSlot }`
- **Rationale:** Zero duplicated color math or hex validation, and existing `app.is_text_input_active()` gating automatically suppresses all hotkeys (`h`/`j`/`k`/`l`, `1`–`4`, `,`, `q`) during Settings text input.
- **Alternatives Considered:** Separate input buffer inside `SettingsState` (risks divergence in hotkey suppression and `Esc` handling).

### Decision 4: Modal Input Routing & Undo/Redo Behavior
- **Choice:** In `src/tui/input.rs`, after `Ctrl+C`, `TextCapture`, and `Ctrl+Z`/`Ctrl+Y` handling, intercept all remaining keyboard and mouse events whenever `app.settings.open` is `true`:
  - `Esc` or `,` closes Settings (note: `Esc` during `TextCapture` is handled earlier and only cancels text capture, keeping Settings open).
  - Clicking `[Close]` in the header or `ActionClose` row, or clicking `[Settings]` in `top_strip_row1` again, closes Settings.
  - Clicking inside `settings.window_rect` activates the clicked Settings row; clicks outside `window_rect` (except `[Settings]` toggle) are absorbed so they do not accidentally mutate the background Gallery or Bottom Bar.
  - Mouse wheel inside `settings.window_rect` scrolls Settings; outside is ignored while modal is open.
- **Rationale:** Keeps `Ctrl+Z`/`Ctrl+Y` working live while tuning global styles in Settings, prevents accidental clicks leaking through the modal, and ensures `Esc` exits inline text input first before dismissing the window.
- **Alternatives Considered:** Disabling `Ctrl+Z`/`Ctrl+Y` while Settings is open (would break live undo verification inside Settings).

## Risks / Trade-offs

- **Short viewports (`60x20`, `80x24`) have limited middle height for ~25 Settings rows** -> Mitigated by vertical scrolling (`scroll_offset` + `ensure_visible` + scroll indicator in title/border + mouse wheel support) and auto-focusing the first interactive row when opened.
- **Empty string vs `None` for `default_separator`** -> Mitigated by treating empty text commit as `None` (no separator) and allowing preset cycling (`None`, `" | "`, `" · "`, `" / "`, `" "`) plus arbitrary non-empty custom strings via inline text edit.
- **Settings open during `LayoutMode::TooSmall` (`< 40x12`)** -> Mitigated by `render_chrome` returning early on `LayoutMode::TooSmall` before rendering any modal overlay, preserving the clean resize guard.
