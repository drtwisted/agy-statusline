# Tasks

## 1. Render Pipeline & Layout Edit-Mode Support

- [x] 1.1 Add `pub edit_mode: bool` (default `false`) and `pub const fn with_edit_mode(mut self, enabled: bool) -> Self` to `RenderOptions` in `src/render/pipeline.rs` (`from_env()` keeps `edit_mode: false`, preserving piped CLI output untouched).
- [x] 1.2 Implement `options.edit_mode == true` rendering in `src/render/layout.rs`:
  - Emit dimmed ghost chips (`◌ <short_label>`, `BrightBlack`, `dim: true`, no outer caps, zero BMP PUA) for `WidgetOutput::Hidden` and empty `Visible` non-separator widgets while keeping `prev_hidden = true` for `merge_target_hidden` cascades.
  - Emit dimmed clickable separator chips (`◌ sep` or dimmed PUA-safe literal) for explicit `separator` widgets (including hidden/orphaned ones) with `widget_index: Some(idx)` and genuine `WidgetHitSpan`s.
  - Preserve `FlexSpacer` items with `widget_index` in Edit mode, rendering expanding dimmed guides (`⇠── flex ──⇢` when `width >= 12`, `⇠─↔─⇢` when `5..12`, `↔` when `1..5`, zero BMP PUA) and emitting genuine `WidgetHitSpan`s.
  - Ensure Stage 2 overflow drops `is_edit_ghost` items before real visible widgets, Stage 3 strictly maintains `display_width <= max_width`, `center_mode` cap mirroring skips `is_edit_ghost` items, and lines with only hidden widgets / flex spacers still emit Edit-mode items.

## 2. Live Preview Mode State, Header Toggle Pill & Hotkey

- [x] 2.1 Add `pub preview_edit_mode: bool` (default `true`) and `pub fn toggle_preview_edit_mode(&mut self)` to `WorkbenchApp` in `src/tui/app.rs`, passing `.with_edit_mode(self.preview_edit_mode)` only to `render_status_line` inside `refresh_previews` (keeping `render_title` and Title dock bar reference at `edit_mode: false`).
- [x] 2.2 Add `pub edit_mode_toggle_rect: Rect` to `WorkbenchLayout` in `src/tui/layout.rs` (allocated in `StatusLine` preview mode inside `compute_bottom_mock_and_ref_rects` with tiered PUA-free labels `"● Edit"` / `"○ In Use"`, `"● Ed"` / `"○ In"`, `"Ed"` / `"In"` and zero overlap across `160x45`, `120x35`, `96x24`, `80x24`, `76x24`, `75x24`, `60x20`, `40x16`, and `40x12`), and render it with `soft_pill_spans` in `src/tui/chrome.rs` (zero square-bracket chrome).
- [x] 2.3 Bind collision-free `KeyCode::Char('e')` (outside text capture/modals) and clicks on `layout.edit_mode_toggle_rect` in `src/tui/input.rs` to `app.toggle_preview_edit_mode()`, and confirm `src/tui/interaction.rs` supports click-to-inspect, click-to-swap, `[`/`]` reorder, and delete on Edit-mode `flex_spacer`, hidden-widget, and explicit-separator `WidgetHitSpan`s.

## 3. Unit & E2E Tests and Full Verification

- [x] 3.1 Add `src/render/layout.rs` unit tests for `edit_mode: true` vs `false` (flex guide width tiers, hidden-widget ghost chips, orphaned/hidden explicit separator chips, `merge_target_hidden` cascade preservation, `center_mode` unaffected by ghost chips, Stage 2/3 overflow dropping ghosts before real widgets, strict `display_width <= max_width`, zero BMP PUA).
- [x] 3.2 Add headless Ratatui `TestBackend` E2E tests (and update any existing In-Use-only test assertions cleanly with a recorded implementation decision) across all 9 canonical sizes (`160x45`, `120x35`, `96x24`, `80x24`, `76x24`, `75x24`, `60x20`, `40x16`, `40x12`) under both `NerdFontMode::On` and `NerdFontMode::Off` verifying: (a) default Edit mode and `e`/click toggle to In-Use mode, (b) zero overlapping `bottom_header` hit rects, (c) zero square-bracket chrome and zero BMP PUA under Nerd Font Off, and (d) click-to-inspect, click-to-swap, `[`/`]` reorder, and delete parity on `flex_spacer`, hidden widget, and explicit `separator`.
- [x] 3.3 Run `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate epic-5-themes-and-caps-wave-2-phase-3-live-preview-edit-and-in-use-modes --strict` and confirm all pass with zero warnings.
