## Purpose

Defines the reusable Option A rounded Symbol Picker modal (availability-aware Nerd Font, Caps, Emoji, and Symbols tabs), clean borderless breathing room around the Property Inspector's widget live preview, Live Preview Edit mode (default) versus In-Use mode with full interaction parity, and the three-phase Tier 3 decomposition of Wave 2.

## ADDED Requirements

### Requirement: Reusable Option A rounded Symbol Picker modal
The workbench TUI SHALL provide a reusable Option A rounded (`BorderType::Rounded`, `╭─╮╰─╯`, zero square-bracket chrome) Symbol Picker modal with tight `label + 2` pill tabs (`cap_bg`-blended on highlighted rows), a 2D clickable symbol grid, `/` live search filtering, custom text input, `Default` and `None` quick actions, staged live preview via `effective_preview_config`, and fixed-slot `( Apply )` / `( Cancel )` buttons committing a single undoable `HistoryStack` mutation.

#### Scenario: Opening, browsing, searching, and committing a symbol with undo
- **WHEN** a user opens the Symbol Picker from any icon, cap, or separator control, navigates or clicks across tabs and grid cells (or filters via `/`), previews the change live in `[4]`, and activates `( Apply )`
- **THEN** `[4] Live Preview` reflects staged selections without mutating `config`, `( Apply )` commits one undoable edit on `HistoryStack`, `( Cancel )` or `Esc` restores the prior value, and modal buttons/hit rects stay aligned across `160x45`..`40x12`

### Requirement: Availability-aware Nerd Font tab and PUA-free parity in Symbol Picker
When Nerd Font is active, the Symbol Picker SHALL show `Caps`, `Nerd Font`, `Emoji`, and `Symbols` tabs (including Powerline/pill PUA glyphs inside `Caps`). When Nerd Font is Off or unavailable, the Symbol Picker SHALL hide the `Nerd Font` tab and exclude BMP PUA (`U+E000..=U+F8FF`) glyphs from `Caps` and modal chrome so zero PUA codepoints emit under Nerd Font Off.

#### Scenario: Switching between Nerd Font On and Off updates visible tabs and guarantees zero PUA
- **WHEN** the Symbol Picker renders under `NerdFontMode::On` versus `NerdFontMode::Off` across `160x45`..`40x12`
- **THEN** `NerdFontMode::On` displays all four tabs (`Caps`, `Nerd Font`, `Emoji`, `Symbols`) with PUA Powerline caps in `Caps`, while `NerdFontMode::Off` hides the `Nerd Font` tab and renders zero `U+E000..=U+F8FF` codepoints anywhere in the modal

### Requirement: Borderless clean margin around Property Inspector widget live preview
The Property Inspector SHALL frame the inspected widget's live preview with a borderless clean margin—1 blank row above, 1 blank row below, and a 2-column horizontal inset—separating the preview cleanly from the header label and the split-edge form rows (with dimmed `·` leaders and right-capped selected rows) below, while collapsing margins gracefully below 10 rows down to `40x12`.

#### Scenario: Standard viewports show padded preview and tight viewports collapse cleanly
- **WHEN** the Property Inspector renders at `160x45`, `120x35`, `80x24`, and `40x12` under Nerd Font On and Off
- **THEN** standard viewports render a blank row above and below the widget preview with 2-column horizontal inset, tight viewports (`height < 10`) collapse spacing cleanly without overlapping form rows, and all Inspector row hit rects remain aligned

### Requirement: Live Preview Edit mode (default) versus In-Use mode with full interaction parity
`[4] Live Preview` SHALL default to **Edit mode**, rendering `flex_spacer` widgets as clickable expanding guides and `hide_when`-hidden widgets and explicit `separator` widgets as dimmed clickable ghost chips via an opt-in `RenderOptions::edit_mode` flag, and SHALL provide a clickable Option A tight-capped `Edit` / `In Use` header pill plus the `e` hotkey to switch to **In-Use mode** (true-to-terminal output).

#### Scenario: Inspecting, swapping, reordering, and deleting hidden widgets and flex spacers in Edit mode
- **WHEN** `[4] Live Preview` is in default Edit mode on a line containing a `flex_spacer`, an explicit `separator`, and a `hide_when`-hidden widget
- **THEN** each renders cleanly with zero BMP PUA codepoints under Nerd Font Off and valid `WidgetHitSpan` hit rects supporting click-to-inspect, click-to-swap, `[`/`]` reorder, and removal, while toggling via `e` or clicking the header pill switches immediately to In-Use mode hiding all edit-only guides and chips

### Requirement: Wave 2 three-phase atomic decomposition
Wave 2 (`epic-5-themes-and-caps-wave-2-pickers-and-preview-ux`) SHALL decompose into three sequential, independently verifiable Tier 3 phase handoffs preserving the full wave prefix: `epic-5-themes-and-caps-wave-2-phase-1-symbol-picker-modal`, `epic-5-themes-and-caps-wave-2-phase-2-inspector-settings-caps-and-preview-spacing`, and `epic-5-themes-and-caps-wave-2-phase-3-live-preview-edit-and-in-use-modes`.

#### Scenario: Verifying Wave 2 phase handoff scaffolding
- **WHEN** Wave 2 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase handoffs exist under `openspec/changes/` with `proposal` done, `isPlanningComplete: false`, and concrete file/test scopes tied back to Wave 2
