# Proposal

## Why

Local workbench preferences (such as suppressing the Welcome startup window, opting into experimental drag-and-drop with its terminal-flakiness caveat, and toggling hover feedback) alongside global status line styling (`E9`: default padding, separator, color level, number format, bold, minimalist, color inheritance, global colors) belong in a dedicated, discoverable Settings window rather than scattered across ad-hoc toggles or repeated startup triggers.

## What Changes

- **Dedicated Settings Window (`src/tui/settings.rs`):**
  - Openable via `,` hotkey or clicking `[Settings]` in the top/footer chrome; dismissible with `Esc` or `Close`.
  - **Workbench Preferences section (`Config.extra["_local"]["workbench"]`):**
    - Checkbox: `Don't show welcome window on startup` (`welcome_dismissed`, default `false`).
    - Checkbox: `Enable experimental mouse drag-and-drop` (`drag_and_drop`, default `false`) accompanied by an explicit caveat noting that terminal drag-and-drop may be flaky in some terminals/tmux/SSH.
    - Checkbox: `Mouse hover feedback` (`hover_feedback`, default `true`).
  - **Global Status Line Styling section (`E9` — `config.globals`):**
    - Interactive controls for `default_padding`, `default_separator`, `color_level`, `number_format`, `global_bold`, `minimalist`, `inherit_colors`, and global `fg` / `bg` colors (reusing Phase 2's color picker).
    - Live updates to the Bottom Status Line preview behind/below, with full undo/redo (`Ctrl+Z`/`Ctrl+Y`) support.
  - **v2 Global Extension Slots:** Read-only placeholders for v2 Gradient (`E4`) and Powerline (`E8`) global defaults.
- **Navigation & Mouse Support (`src/tui/input.rs`, `src/tui/chrome.rs`):**
  - Wire `,` / `[Settings]` trigger, `hjkl`/arrow/click navigation inside the Settings window, and scroll-wheel routing.
- **Headless Tests (`tests/tui_settings_window.rs`):**
  - Deterministic `TestBackend` tests verifying Settings open/close, `_local.workbench` preference persistence and portable-export stripping, `E9` global style edits updating live preview and undo stack, and drag-and-drop toggle + caveat rendering.

## Capabilities

### New Capabilities
- `tui-settings-window`: Dedicated Settings window managing local `_local.workbench` preferences and `E9` global status line styling with live preview and undo/redo support.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-8-interactive-workbench-tui/`.
- Depends on: `wave-8-phase-2-gallery-inspector-and-mouse-interaction`.
- Consumed by: `wave-8-phase-4-welcome-themes-host-and-dialogs`, `wave-8-phase-5-e2e-verification-and-tui-polish`.
