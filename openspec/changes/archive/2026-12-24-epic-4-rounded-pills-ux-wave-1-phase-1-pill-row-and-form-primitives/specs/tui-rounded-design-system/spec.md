# Spec Delta

## MODIFIED Requirements

### Requirement: Shared UTF-8 rounded border and soft pill primitives
The TUI SHALL provide shared style primitives in `src/tui/style.rs` that construct `BorderType::Rounded` (`╭─╮╰─╯`) blocks and render solid-fill pills as tight `<U+E0B6><label><U+E0B4>` capsules (zero inner spaces, optional `cap_bg` blending) when Nerd Font is enabled and `" <label> "` when OFF, yielding identical `display_width_plain(label) + 2` cell width across both modes.

#### Scenario: Building rounded blocks and soft pills with Nerd Font off versus on
- **WHEN** `rounded_block`, `soft_pill_spans`, `soft_pill_spans_on_bg`, and `soft_pill_width` render pills under `NerdFontMode::Off` versus `NerdFontMode::On`
- **THEN** containers use `BorderType::Rounded`, `NerdFontMode::On` renders tight `U+E0B6` + `label` + `U+E0B4` with zero inner spaces (and `cap_bg` applied to both cap spans when nested inside a highlighted row), `NerdFontMode::Off` renders `" label "` with zero BMP PUA glyphs, and both modes measure identically to `display_width_plain(label) + 2`

## ADDED Requirements

### Requirement: Shared selected-action pill and slot primitives
`src/tui/style.rs` SHALL provide `selected_action_pill_spans` and `action_button_slot_spans` so selected action buttons drop `( )` and render as tight rounded-capped solid accent pills with optional `cap_bg`, supporting both fixed `label + 4` modal slots and compact `label + 2` list slots while unselected buttons remain `( <label> )`.

#### Scenario: Rendering fixed-slot and compact action buttons across Nerd Font modes
- **WHEN** `selected_action_pill_spans` and `action_button_slot_spans` render selected versus unselected buttons with `fixed_slot = true` and `fixed_slot = false` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** fixed-slot buttons always measure `display_width_plain(label) + 4` whether selected or unselected, compact selected buttons measure `display_width_plain(label) + 2` with `cap_bg` applied to caps when provided, unselected buttons render `( label )`, and Nerd Font OFF emits zero BMP PUA glyphs

### Requirement: Shared right-capped selected-row primitive
`src/tui/style.rs` SHALL provide `selected_row_line(line, width, icons)` that lifts selected-row contrast, fills `0..(width - 1)` with `Color::DarkGray` while preserving explicit non-`Reset` child backgrounds, clips overflowing spans by terminal column width, and places `U+E0B4` at `width - 1` when Nerd Font is enabled (falling back to full-width `Color::DarkGray` when OFF).

#### Scenario: Truncating, contrast-lifting, and right-capping selected rows
- **WHEN** `selected_row_line` processes short, exact-fit, and overflowing multi-span lines containing `Color::DarkGray` fg, `Modifier::DIM`, and nested explicit-background pills under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** total rendered width equals `width`, `Color::DarkGray` fg is lifted to `Color::Gray` with `DIM` stripped, nested explicit backgrounds are preserved, `NerdFontMode::On` places `U+E0B4` with `bg = Reset` at column `width - 1` when `width >= 2`, and `NerdFontMode::Off` emits zero BMP PUA glyphs

### Requirement: Shared split-edge form-row primitive
`src/tui/style.rs` SHALL provide `split_form_row_line` aligning labels flush-left without trailing `:`, aligning controls flush-right against a consistent zero-jitter right edge (`width - 1` when Nerd Font is ON, else `width`), filling unselected gaps `>= 3` with dimmed `·` leaders and selected gaps with spaces, and returning `control_start_col`.

#### Scenario: Aligning split-edge form rows across unselected, selected, and narrow widths
- **WHEN** `split_form_row_line` builds unselected and selected rows across wide and narrow widths under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** trailing `:` is stripped from labels, `control_start_col` is identical between unselected and selected rows for the same inputs (zero horizontal jitter), unselected rows draw dimmed `·` leaders whenever `gap >= 3` while selected rows use spaces, narrow rows truncate labels cleanly without overlapping controls, and rendered content width fits within the allocated right edge
