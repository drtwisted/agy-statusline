# Proposal

## Why

Before migrating individual TUI bars, screens, and dialogs to tight rounded pill caps, right-capped selected rows, rounded-capped selected buttons, and split-edge flush-left/flush-right form rows, `src/tui/style.rs` needs clean, zero-jitter, unit-tested shared primitives that enforce exact cell-width parity across Nerd Font ON and OFF modes.

## What Changes

- Update `soft_pill_spans` and `soft_pill_width` in `src/tui/style.rs` so Nerd Font capped pills render `<U+E0B6><label><U+E0B4>` with zero inner padding spaces (exact `display_width_plain(label) + 2` cell width matching UTF-8 `" <label> "`), and add `soft_pill_spans_on_bg` supporting explicit `cap_bg: Option<Color>` for pills nested inside highlighted `Color::DarkGray` rows.
- Add `selected_action_pill_spans` and `action_button_slot_spans` in `src/tui/style.rs` so selected action buttons drop `( )` and render as tight rounded-capped solid accent pills, supporting both fixed `label_w + 4` slots (for horizontal modal button rows) and compact slots (for list action rows with `cap_bg`).
- Add `selected_row_line(line, width, icons)` in `src/tui/style.rs` that applies `lift_selected_row_contrast`, fills `0..(width - 1)` with `Color::DarkGray` (preserving explicit non-Reset child backgrounds), and places `U+E0B4` (`fg = Color::DarkGray, bg = Reset`) in column `width - 1` when Nerd Font is enabled (falling back cleanly to full-width `Color::DarkGray` when OFF).
- Add `split_form_row_line(prefix, label, label_style, control_spans, width, selected, icons) -> (Line<'static>, u16)` in `src/tui/style.rs` aligning labels flush-left (without trailing `:`), aligning controls/check-circles flush-right against a consistent right edge (`width - 1` under Nerd Font ON, `width` under OFF) for zero horizontal jitter, drawing dimmed `·` leaders when `!selected && gap >= 3`, hiding leaders when `selected`, truncating long labels cleanly on narrow rows, and returning the exact `control_start_col` offset.
- Update and expand unit tests in `src/tui/style.rs` covering width parity, nested `cap_bg`, selected button slots, right-capped row truncation/contrast lifting, and split-edge leader/offset math across Nerd Font ON and OFF.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tui-rounded-design-system`: Implement and unit-test the tight rounded-cap pill, selected action button, right-capped selected-row, and split-edge form-row primitives in `src/tui/style.rs`.

## Impact

- Parent Wave: `openspec/changes/epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights/`
- Depends on: Wave 1 design (`D-001`..`D-005`) and existing `src/tui/icons.rs` + `src/tui/style.rs`.
- Consumed by: `epic-4-rounded-pills-ux-wave-1-phase-2-bars-gallery-themes-and-picker-caps` and `epic-4-rounded-pills-ux-wave-1-phase-3-form-alignment-buttons-and-e2e`.
- Concrete files: `src/tui/style.rs` (plus any minimal test expectation updates in `src/tui/chrome.rs` if `soft_pill_width` changes existing top-strip unit assertions).
- Verification: `cargo test --lib tui::style`, `cargo test`, and `cargo clippy --all-targets -- -D warnings`.
