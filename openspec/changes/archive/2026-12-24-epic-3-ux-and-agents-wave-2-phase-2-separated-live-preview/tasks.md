# Tasks

## 1. Preview Dock State, Layout Geometry, and Header Compaction

- [x] 1.1 Add `PreviewDockMode`, `show_preview_reference` (session-only, default `false`), `themes_auto_ref_suppressed`, `preview_dock_mode()`, and `toggle_preview_reference()` to `src/tui/app.rs` (resetting `themes_auto_ref_suppressed` on tab switches and `ThemeApplyMode` changes in `src/tui/themes.rs`); verify `cargo test --lib tui::app` passes.
- [x] 1.2 Update `WorkbenchLayout` and `compute_for_frame` in `src/tui/layout.rs` to accept `PreviewDockMode`, isolate `title_preview_rect` (only `WindowTitle` mode) vs `preview_line_rects` and `line_action_rects` (only `StatusLine` mode), compute `ref_toggle_rect`, `ref_divider_rect`, and `ref_preview_rects` (preserving `middle_area.height >= 3`), and compact `bottom_header` cleanly without overlap across `40x12`..`160x45`; verify `cargo test --lib tui::layout` passes.

## 2. Dock Rendering, Input Routing, and Verification

- [x] 2.1 Update `src/tui/mod.rs`, `src/tui/chrome.rs`, and `src/tui/input.rs` to pass `app.preview_dock_mode()`, render `4 Live Preview` vs `4 Title Preview` (using `rounded_block_plain`), render clickable `○ Title Ref` / `● Title Ref` / `● Title Ref (auto)` / `○ Bar Ref` / `● Bar Ref` pill, render dimmed non-interactive `Ref Title │ ...` / `Ref Bar │ ...` rows below/above a hairline divider, bind hotkey `v` and clicks on `ref_toggle_rect`, ensure clicks/hovers on reference rows are no-ops, and surface `v Toggle Ref` in the footer; verify `cargo test --lib tui::chrome` and `cargo test --lib tui::input` pass.
- [x] 2.2 Update and add integration/E2E tests in `tests/tui_shell_and_layout.rs`, `tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_welcome_themes_host_dialogs.rs`, and `tests/tui_e2e_workbench.rs` verifying strict tab-based separation, `v` and click Reference toggling, read-only click isolation, `[Themes]` auto-reveal/revert on `LinesAndTitle`/`Full`, and zero-overlap geometry across `40x12`, `60x20`, `80x24`, `120x35`, and `160x45`, and verify `cargo test` and `cargo clippy --all-targets -- -D warnings` pass.

## Workflow follow-up

- Run independent Step 2 verification (`VERDICT: PASS`), sync `tui-decluttered-chrome-and-theme-browser` and `tui-shell-state-and-layout` specs, archive `epic-3-ux-and-agents-wave-2-phase-2-separated-live-preview`, run `decisions.py sync`, and tick Task `2.2` in `epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui/tasks.md`.
