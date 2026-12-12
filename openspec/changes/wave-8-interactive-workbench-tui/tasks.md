# Tasks

## 1. Wave 8 Phase Handoff Scaffolding

- [x] 1.1 Scaffold all five proposal-only child phase OpenSpec changes (`wave-8-phase-1-tui-shell-state-and-layout`, `wave-8-phase-2-gallery-inspector-and-mouse-interaction`, `wave-8-phase-3-settings-window-and-workbench-prefs`, `wave-8-phase-4-welcome-themes-host-and-dialogs`, and `wave-8-phase-5-e2e-verification-and-tui-polish`) and verify all five appear cleanly in `openspec list --json`

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Plan, implement, verify, and archive `wave-8-phase-1-tui-shell-state-and-layout` (RAII terminal lifecycle, CLI `--config`/`CliEnv` wiring, `WorkbenchApp` state, bounded undo/redo, `_local.workbench` prefs, `StyledRun` -> Ratatui span bridge, responsive breakpoints, top title/tab/mock-state/`F8`-banner/bottom-bar/footer chrome); verify with `cargo test` and `cargo clippy --all-targets`
- [x] 2.2 Plan, implement, verify, and archive `wave-8-phase-2-gallery-inspector-and-mouse-interaction` (Depends on: `wave-8-phase-1-tui-shell-state-and-layout`; multi-column live-preview Widget Gallery with `/` search & category filter, schema-driven Property Inspector with 16/256/truecolor picker, `E7` hide rules, Window Title editor, v2 slots, click-activate/hover-place-or-swap mouse model, vim `hjkl` & `1`–`4` section focus, keyboard parity, opt-in experimental drag-and-drop); verify with `cargo test` and `cargo clippy --all-targets`
- [ ] 2.3 Plan, implement, verify, and archive `wave-8-phase-3-settings-window-and-workbench-prefs` (Depends on: `wave-8-phase-2-gallery-inspector-and-mouse-interaction`; dedicated Settings window managing `_local.workbench` preferences and `E9` `config.globals` with live preview updates, undo support, and portable-export cleanliness); verify with `cargo test` and `cargo clippy --all-targets`
- [ ] 2.4 Plan, implement, verify, and archive `wave-8-phase-4-welcome-themes-host-and-dialogs` (Depends on: `wave-8-phase-3-settings-window-and-workbench-prefs`; Welcome startup window with unchecked `"Don't show again"` box & upfront setup options, `[Themes]` live-preview tab, `[Host: agy]` management tab, Import/Export modal with v2 `custom_command` warning, `F8` corrupt-overwrite modal, dirty quit guard, and `?` Help overlay); verify with `cargo test` and `cargo clippy --all-targets`
- [ ] 2.5 Plan, implement, verify, and archive `wave-8-phase-5-e2e-verification-and-tui-polish` (Depends on: `wave-8-phase-4-welcome-themes-host-and-dialogs`; end-to-end headless `TestBackend` journeys across all screens, modals, and responsive breakpoints plus piped-mode terminal-isolation checks); verify with `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`

## Workflow follow-up

- Execute `wave-8-phase-1-tui-shell-state-and-layout` through `wave-8-phase-5-e2e-verification-and-tui-polish` sequentially via `apply-wave`.
- Once all five phases are completed and archived, sync `interactive-workbench-tui` to `openspec/specs/`, sync Wave 8 decisions via `decisions.py sync --change wave-8-interactive-workbench-tui`, and archive `wave-8-interactive-workbench-tui`.
