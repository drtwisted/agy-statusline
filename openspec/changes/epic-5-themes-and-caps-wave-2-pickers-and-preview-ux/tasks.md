# Tasks

## 1. Wave 2 Phase Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 3 Phase handoffs (`epic-5-themes-and-caps-wave-2-phase-1-symbol-picker-modal`, `epic-5-themes-and-caps-wave-2-phase-2-inspector-settings-caps-and-preview-spacing`, and `epic-5-themes-and-caps-wave-2-phase-3-live-preview-edit-and-in-use-modes`) via `openspec new change` and verify all three appear in `openspec list`.

## 2. Phase Planning and Execution Tracking

- [ ] 2.1 Complete `epic-5-themes-and-caps-wave-2-phase-1-symbol-picker-modal` (reusable Option A rounded `src/tui/symbol_picker.rs` modal with availability-aware `Nerd Font` tab & PUA filtering, `Caps`/`Emoji`/`Symbols`, `/` search, custom entry, `Default`/`None`, `effective_preview_config` live staging, and `TestBackend` assertions across `160x45`..`40x12`) via `apply-wave` and verify `cargo test --lib tui::`, `cargo test`, and `cargo clippy --all-targets -- -D warnings`.
- [ ] 2.2 Complete `epic-5-themes-and-caps-wave-2-phase-2-inspector-settings-caps-and-preview-spacing` (wire Symbol Picker into Inspector icons/glyphs/caps/separators and Settings `default_separator`/global caps, add cap color picker rows and global `center_mode` stepper, add borderless clean margin around Inspector widget live preview, and verify `TestBackend` hit rects & Nerd Font On/Off PUA-free parity across `160x45`..`40x12`) via `apply-wave` and verify `cargo test` and `cargo clippy --all-targets -- -D warnings`.
- [ ] 2.3 Complete `epic-5-themes-and-caps-wave-2-phase-3-live-preview-edit-and-in-use-modes` (`RenderOptions::edit_mode` with clickable expanding `flex_spacer` guides and dimmed clickable hidden-widget/separator chips, `[4] Live Preview` Edit [default] vs In-Use header pill + `e` hotkey, full inspect/swap/reorder/delete parity, and `TestBackend` E2E matrix across `160x45`..`40x12` under Nerd Font On & Off) via `apply-wave` and verify `cargo test` and `cargo clippy --all-targets -- -D warnings`.

## Workflow follow-up

- Execute Phases `2.1` through `2.3` sequentially using `apply-wave`.
- Once all three phases are archived and checked off, validate `epic-5-themes-and-caps-wave-2-pickers-and-preview-ux --strict`, sync specs (`tui-symbol-picker-and-preview-modes`, `tui-gallery-inspector-and-interaction`, `tui-settings-window`, `tui-decluttered-chrome-and-theme-browser`), archive Wave 2, and run `decisions.py sync --change epic-5-themes-and-caps-wave-2-pickers-and-preview-ux`.
