# Spec Delta

## MODIFIED Requirements

### Requirement: Shared UTF-8 rounded border and soft pill primitives
The TUI SHALL provide shared style primitives in `src/tui/style.rs` that construct `BorderType::Rounded` (`╭─╮╰─╯`) blocks and render solid-fill pills as tight `<U+E0B6><label><U+E0B4>` capsules (zero inner spaces, optional `cap_bg` blending) when Nerd Font is enabled and `" <label> "` when OFF, yielding identical `display_width_plain(label) + 2` cell width across both modes.

#### Scenario: Building rounded blocks and soft pills with Nerd Font off versus on
- **WHEN** `rounded_block`, `soft_pill_spans`, `soft_pill_spans_on_bg`, and `soft_pill_width` render pills under `NerdFontMode::Off` versus `NerdFontMode::On`
- **THEN** containers use `BorderType::Rounded`, `NerdFontMode::On` renders tight `U+E0B6` + `label` + `U+E0B4` with zero inner spaces (and `cap_bg` applied to both cap spans when nested inside a highlighted row), `NerdFontMode::Off` renders `" label "` with zero BMP PUA glyphs, and both modes measure identically to `display_width_plain(label) + 2`

## ADDED Requirements

### Requirement: Selected action buttons as tight rounded-capped pills
When an action button is selected in a modal dialog button row or a list-view action row, the shared button primitive SHALL drop surrounding parentheses and render a tight rounded-capped solid accent pill (`<U+E0B6><label><U+E0B4>` under Nerd Font ON, `" <label> "` solid pill under Nerd Font OFF, with `cap_bg` blended inside selected rows), keeping a fixed `display_width(label) + 4` slot in horizontal modal button rows while unselected buttons remain `( <label> )`.

#### Scenario: Focusing modal dialog buttons and list action rows without horizontal jitter
- **WHEN** focus moves across action buttons in Quit Guard, Import/Export, Corrupt Overwrite, Host Conflict, Help, Inspector, Settings, Host, or Welcome under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** the focused button renders as a tight rounded-capped solid accent pill without parentheses, sibling buttons in horizontal rows remain at identical x-coordinates, unselected buttons stay `( label )`, and mouse click hit rects align with rendered buttons

### Requirement: Full-width right-capped selected item highlights
Selected list rows across Inspector, Settings, Themes, Host, Welcome, and Import/Export SHALL render via a shared selected-row helper that fills columns `0..(width - 1)` with `Color::DarkGray`, applies `lift_selected_row_contrast`, and places `U+E0B4` (`fg = Color::DarkGray, bg = Reset`) in column `width - 1` when Nerd Font is enabled, falling back to a full-width rectangular highlight when Nerd Font is OFF.

#### Scenario: Rendering right-capped selected rows with contrast lifting under Nerd Font On versus Off
- **WHEN** a list row is highlighted across Inspector, Settings, Themes, Host, Welcome, or Import/Export at `160x45` down to `40x12`
- **THEN** `NerdFontMode::On` fills `0..(width - 1)` with `Color::DarkGray` and places `U+E0B4` at column `width - 1` without clipping or leaking `Color::DarkGray` fg / `Modifier::DIM` text, and `NerdFontMode::Off` fills `0..width` with `Color::DarkGray` and zero BMP PUA glyphs

### Requirement: Split-edge form rows with dimmed dot leaders and flush-right checklists
Form rows across Inspector, Settings, Welcome, Host, and Dialogs SHALL use a shared split-edge helper aligning labels flush-left (without trailing `:`) and interactive controls or checklist check-circles flush-right against a consistent right edge (`width - 1` when Nerd Font is ON, `width` when OFF), drawing dimmed `·` leaders on unselected rows and hiding leaders on selected rows while returning exact right-aligned control offsets for hit-testing.

#### Scenario: Rendering split-edge form rows and checklists across unselected, selected, and narrow widths
- **WHEN** form rows (switches, steppers, tri-state indicators, text fields, color swatch rows, and `hide_when`/multi-select checklists) render unselected versus selected at `160x45` through `40x12`
- **THEN** labels align flush-left without trailing `:`, controls and check-circles align flush-right with zero horizontal shift when selection moves, unselected rows fill gaps >= 3 cols with dimmed `·` leaders while selected rows use clean spaces inside the `DarkGray` bar, narrow rows truncate labels cleanly before colliding with controls, and right-aligned `( × )` / stepper hit rects stay exact

### Requirement: Wave 1 three-phase atomic decomposition
Wave 1 SHALL decompose implementation into three sequential, independently verifiable Tier 3 phase handoffs carrying the full parent wave prefix: `epic-4-rounded-pills-ux-wave-1-phase-1-pill-row-and-form-primitives`, `epic-4-rounded-pills-ux-wave-1-phase-2-bars-gallery-themes-and-picker-caps`, and `epic-4-rounded-pills-ux-wave-1-phase-3-form-alignment-buttons-and-e2e`.

#### Scenario: Verifying Wave 1 phase handoff scaffolding
- **WHEN** Wave 1 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase changes exist under `openspec/changes/` with concrete file and verification scopes linked back to `epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights`
