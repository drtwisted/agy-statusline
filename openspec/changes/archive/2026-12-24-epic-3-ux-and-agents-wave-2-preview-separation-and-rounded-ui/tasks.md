# Tasks

## 1. Wave 2 Phase Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 3 phase handoffs (`epic-3-ux-and-agents-wave-2-phase-1-rounded-chrome-primitives`, `epic-3-ux-and-agents-wave-2-phase-2-separated-live-preview`, and `epic-3-ux-and-agents-wave-2-phase-3-rounded-screens-and-modals`) via `openspec new change` and verify all three appear in `openspec list`.

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Execute `epic-3-ux-and-agents-wave-2-phase-1-rounded-chrome-primitives` via `apply-wave` (`src/tui/style.rs` rounded block, soft pill, Nerd Font rounded cap, color-coded semantic switch, check-circle, and tri-state helpers plus UTF-8 `TuiIcons` update in `src/tui/icons.rs`) and verify `cargo test --lib tui::icons`, `cargo test --lib tui::style`, and `cargo clippy --all-targets -- -D warnings` pass.
- [x] 2.2 Execute `epic-3-ux-and-agents-wave-2-phase-2-separated-live-preview` via `apply-wave` (strict tab-based Status Line vs Window Title separation in `[4] Live Preview`, session-only `v` / clickable Reference toggle, `[Themes]` auto-reveal on title-affecting scopes, non-interactive dimmed Reference rows, and narrow `40`–`60` col header compaction) and verify `cargo test --lib tui::layout`, `cargo test --test tui_shell_and_layout`, and `cargo test` pass.
- [x] 2.3 Execute `epic-3-ux-and-agents-wave-2-phase-3-rounded-screens-and-modals` via `apply-wave` (Option A `BorderType::Rounded` borders, soft pills, and color-coded semantic switches/check-circles across `chrome.rs`, `gallery.rs`, `inspector.rs`, `themes.rs`, `host_tab.rs`, `settings.rs`, `welcome.rs`, and `dialogs.rs`, plus full TUI integration/E2E verification across `40x12`..`160x45`) and verify `cargo test` and `cargo clippy --all-targets -- -D warnings` pass.

## Workflow follow-up

- Execute each Tier 3 phase handoff (`epic-3-ux-and-agents-wave-2-phase-1..3-*`) sequentially via `apply-wave`.
- Once all Wave 2 phases finish (`2.1` through `2.3` checked), validate `epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui` strictly, sync specs, archive the wave, and run `decisions.py sync --change epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui`.
