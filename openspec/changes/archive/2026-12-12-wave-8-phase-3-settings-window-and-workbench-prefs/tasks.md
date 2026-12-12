# Tasks

## 1. Settings Window State, Module, and Chrome Wiring

- [x] 1.1 Expose reusable color-picker helpers (`step_color_value`, `format_color_display`, `format_color_for_hex_input`) in `src/tui/inspector.rs`, add `GlobalColorSlot`, `SettingsState`, `TextCapture::SettingsDefaultSeparator`, and `TextCapture::SettingsHexColor` in `src/tui/app.rs` and `src/tui/mod.rs` (with `open_settings`/`close_settings`/`toggle_settings` helpers and `cancel_text_capture` clearing `settings.hex_error`), and verify `cargo check --all-targets` compiles cleanly.
- [x] 1.2 Implement `src/tui/settings.rs` with flat scrollable `SettingsRow` definitions, `build_settings_rows`, `apply_settings_row`, `commit_settings_text_capture`, `handle_settings_click`, and `render_settings_window` anchored inside `layout.middle_area` (leaving the Bottom Status Line live preview visible below) covering `_local.workbench` preferences (`welcome_dismissed`, `drag_and_drop` with explicit terminal/tmux/SSH flakiness caveat, `hover_feedback`), all `E9` `config.globals` controls (`default_padding` left/right, `default_separator` cycle + inline text capture + clear, `color_level`, `number_format` mode & decimals, `global_bold`, `minimalist`, `inherit_colors`, global `fg`/`bg` 16/256/truecolor picker + clear), read-only v2 global slots (`Gradient (E4)`, `Powerline (E8)`), `[Close]` header and row actions, and unit tests; verify with `cargo test tui::settings`.
- [x] 1.3 Wire Settings lifecycle and modal focus trapping in `src/tui/input.rs` and `src/tui/chrome.rs` (`,` hotkey and `[Settings]` top-strip click to open/toggle, `Esc`/`[Close]` dismissal, `hjkl`/arrow/`g`/`G`/`Enter`/`Space`/`+`/`-` navigation, mouse click and scroll-wheel routing isolated to the Settings window while open, `Ctrl+Z`/`Ctrl+Y` live undo/redo, text-capture commit/cancel routing, and `, Settings` footer hint); verify with `cargo test tui::`.

## 2. Headless Integration Tests and Quality Verification

- [x] 2.1 Add deterministic headless `TestBackend` integration tests in `tests/tui_settings_window.rs` covering Settings open/close via `,`/`[Settings]`/`Esc`/`[Close]`, `_local.workbench` persistence through `save_config`/`load_config` and stripping via `export_portable`, `E9` global style edits updating the live Bottom Status Line preview with `Ctrl+Z`/`Ctrl+Y` undo/redo, global `fg`/`bg` 16/256/truecolor/clear and invalid-hex handling, drag-and-drop caveat text, read-only v2 global slots, inline text-capture hotkey suppression, modal event isolation, and responsive rendering across `160x45`, `120x35`, `80x24`, `60x20`, and `36x10`; verify with `cargo test --test tui_settings_window`.
- [x] 2.2 Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`, confirming all workspace tests and lints pass with zero warnings.

## Workflow follow-up

- Run independent higher-tier Step 2 verification on the completed implementation.
- Sync `tui-settings-window` to `openspec/specs/`, archive `wave-8-phase-3-settings-window-and-workbench-prefs`, sync decisions, and mark Task 2.3 `[x]` in `openspec/changes/wave-8-interactive-workbench-tui/tasks.md`.
