# Proposal

## Why

In `[4] Live Preview`, `flex_spacer` elements render as invisible whitespace and `hide_when`-hidden widgets or orphaned explicit `separator` widgets disappear completely, preventing users from seeing, clicking, inspecting, reordering, or deleting them. Making **Edit mode** the default with a one-key/one-click toggle to **In-Use mode** solves this while preserving true-to-terminal previews.

## What Changes

- Add opt-in `edit_mode: bool` (default `false`, preserving piped CLI output untouched) to `RenderOptions` in `src/render/pipeline.rs` and implement Edit-mode rendering in `src/render/layout.rs`: clickable expanding `flex_spacer` guides (`⇠── flex ──⇢` / compact `↔`), dimmed clickable ghost chips for `hide_when`/empty hidden widgets (`◌ <name>`), and dimmed clickable chips for explicit `separator` widgets (`◌ sep`), all emitting genuine `WidgetHitSpan`s with zero BMP PUA codepoints and strict `display_width <= max_width` overflow guarantees.
- Add `preview_edit_mode: bool` (default `true`) to `WorkbenchApp`, wire an Option A tight-capped `Edit` / `In Use` toggle pill into `[4]` `bottom_header` (`src/tui/layout.rs` + `src/tui/chrome.rs`, compacting cleanly without overlap across `160x45`..`40x12`), and bind the collision-free `e` hotkey + mouse click in `src/tui/input.rs`.
- Ensure full interaction parity (click-to-inspect, click-to-swap, `[`/`]` reorder, delete) for Edit-mode flex guides and hidden-widget/separator chips via `src/tui/interaction.rs`.
- Add comprehensive render unit tests and headless Ratatui `TestBackend` E2E tests across all canonical sizes (`160x45`..`40x12`) under both Nerd Font On and Off.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tui-symbol-picker-and-preview-modes`: Live Preview Edit mode (default) vs In-Use mode with clickable flex guides, dimmed hidden-widget/separator chips, and full interaction parity.
- `tui-decluttered-chrome-and-theme-browser`: Add tight-capped `Edit` / `In Use` header toggle pill and `e` hotkey in `4 Live Preview` without overlapping header hit rects across `160x45`..`40x12`.

## Impact

- Parent wave: `openspec/changes/epic-5-themes-and-caps-wave-2-pickers-and-preview-ux/`
- Depends on: `epic-5-themes-and-caps-wave-2-phase-2-inspector-settings-caps-and-preview-spacing`, Wave 2 D-003
- Consumed by: Wave 3 (`epic-5-themes-and-caps-wave-3-theme-sharing-and-pills`)
- **TUI Parity Impact:** Affects Nerd Font ON/OFF parity (zero `U+E000..=U+F8FF` in Edit-mode guides/chips and header pill when Off), `[4]` `bottom_header` and line widget mouse hit rects, and narrow widths (`160x45`..`40x12`).
- Target files: `src/render/pipeline.rs`, `src/render/layout.rs`, `src/tui/app.rs`, `src/tui/layout.rs`, `src/tui/chrome.rs`, `src/tui/input.rs`, `src/tui/interaction.rs`, `tests/tui_*.rs`.
- Verification: `cargo test`, `cargo clippy --all-targets -- -D warnings`.
