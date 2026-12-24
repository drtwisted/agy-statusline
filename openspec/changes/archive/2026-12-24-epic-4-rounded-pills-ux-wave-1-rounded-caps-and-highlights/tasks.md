# Tasks

## 1. Wave 1 Phase Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 3 Phase handoff changes (`epic-4-rounded-pills-ux-wave-1-phase-1-pill-row-and-form-primitives`, `epic-4-rounded-pills-ux-wave-1-phase-2-bars-gallery-themes-and-picker-caps`, and `epic-4-rounded-pills-ux-wave-1-phase-3-form-alignment-buttons-and-e2e`) via `openspec new change` and verify all three appear with `proposal` done and `isPlanningComplete: false` in `openspec list`.

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Execute `epic-4-rounded-pills-ux-wave-1-phase-1-pill-row-and-form-primitives` via `apply-wave` (tight `label + 2` `soft_pill_spans`/`soft_pill_spans_on_bg`, `selected_action_pill_spans`/`action_button_slot_spans`, `selected_row_line`, and `split_form_row_line` in `src/tui/style.rs`) and verify `cargo test --lib tui::style` and `cargo clippy --all-targets -- -D warnings` pass.
- [x] 2.2 Execute `epic-4-rounded-pills-ux-wave-1-phase-2-bars-gallery-themes-and-picker-caps` via `apply-wave` (tight rounded caps across top strip, fixed 22-col `Mock` / `Ref` / preview toolbar buttons, Gallery tabs & `ACTIVE` badge, Color Picker tabs & all swatch chips, Themes tabs/scope & right-capped contrast-lifted rows, and Window Title strip) and verify `cargo test --lib tui::`, `cargo test --test tui_shell_and_layout --test tui_color_picker`, and `cargo clippy --all-targets -- -D warnings` pass.
- [x] 2.3 Execute `epic-4-rounded-pills-ux-wave-1-phase-3-form-alignment-buttons-and-e2e` via `apply-wave` (split-edge form rows with flush-left labels, dimmed `·` leaders on unselected rows, flush-right controls & checklists, right-capped selected rows, and tight rounded-capped selected action buttons across Inspector, Settings, Host, Welcome, and Dialogs + full E2E verification across `40x12`..`160x45`) and verify `cargo test` and `cargo clippy --all-targets -- -D warnings` pass.

## Workflow follow-up

- Execute Phases `2.1` through `2.3` sequentially via `apply-wave`.
- Once all three phases are archived and checked off, sync Wave 1 specs cleanly, archive `epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights`, and run `decisions.py sync --change epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights`.
- Next unblocked Wave: `epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines` via `plan-waves`.
