# Tasks

## 1. Shared Style Primitives in `src/tui/style.rs`

- [x] 1.1 Update `soft_pill_spans` and `soft_pill_width` and add `soft_pill_spans_on_bg` in `src/tui/style.rs` for tight `<U+E0B6><label><U+E0B4>` caps (`display_width_plain(label) + 2` width parity across Nerd Font ON/OFF, optional `cap_bg` blending), update and expand `style.rs` unit tests for both modes and nested `cap_bg`, and verify `cargo test --lib tui::style` passes.
- [x] 1.2 Add `selected_action_pill_spans` and `action_button_slot_spans` in `src/tui/style.rs` supporting fixed `label_w + 4` modal button slots and compact `label_w + 2` list action slots with optional `cap_bg` and unselected `( <label> )` styling, add unit tests covering Nerd Font ON/OFF and slot-width invariants, and verify `cargo test --lib tui::style` passes.
- [x] 1.3 Add internal span-width/clipping helpers and `selected_row_line(line, width, icons)` in `src/tui/style.rs` (`lift_selected_row_contrast`, `Color::DarkGray` fill preserving explicit non-`Reset` child backgrounds, `U+E0B4` cap at column `width - 1` when `icons.enabled && width >= 2`, clean fallback when OFF or `width <= 1`), add unit tests covering short/exact/overflowing lines and nested backgrounds, and verify `cargo test --lib tui::style` passes.
- [x] 1.4 Add `split_form_row_line(prefix, label, label_style, control_spans, width, selected, icons) -> (Line<'static>, u16)` in `src/tui/style.rs` (strip trailing `:`, flush-left label with clean truncation, flush-right controls against consistent right edge `width - 1` under Nerd Font ON / `width` under OFF, dimmed `·` leaders when `!selected && gap >= 3`, spaces when `selected || gap < 3`, exact `control_start_col`), add unit tests covering unselected/selected zero-jitter, leader thresholds, narrow truncation, and Nerd Font ON/OFF, and verify `cargo test --lib tui::style` passes.

## 2. Workspace Compatibility & Verification

- [x] 2.1 Remove obsolete dummy outer `Span::raw(" ")` padding on inactive Nerd Font top-strip tabs in `src/tui/chrome.rs` and update tight-pill width/text assertions in `src/tui/layout.rs` and `tests/tui_shell_and_layout.rs`, then verify `cargo test` and `cargo clippy --all-targets -- -D warnings` pass with zero warnings.

## Workflow follow-up

- Independently verify Phase 1 via `apply-wave` Step 2 (`VERDICT: PASS`) before archiving.
- Sync specs, archive `epic-4-rounded-pills-ux-wave-1-phase-1-pill-row-and-form-primitives`, sync decisions, and check off task `2.1` in `epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights/tasks.md`.
