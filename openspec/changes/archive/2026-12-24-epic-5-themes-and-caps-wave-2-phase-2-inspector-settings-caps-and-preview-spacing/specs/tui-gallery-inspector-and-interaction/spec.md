# Spec Delta

## ADDED Requirements

### Requirement: Symbol Picker and per-widget cap/separator controls in Property Inspector
The Property Inspector SHALL open the shared Option A rounded Symbol Picker modal when activating (`Enter`, `Space`, or click) any glyph/symbol row (`OptionGlyph` including `icon`, `custom_symbol`, `separator`, plus Common Styling per-widget `start_cap`, `end_cap`, and `separator` overrides) and SHALL expose per-widget `start_cap_fg` and `end_cap_fg` compact swatch rows opening the shared Visual Color Picker.

#### Scenario: Activating glyph, cap, separator, and cap-color rows in Property Inspector
- **WHEN** a user inspects a widget and activates its `Icon`, `Symbol`, `Start Cap`, `End Cap`, `Separator`, `Start Cap Color`, or `End Cap Color` row
- **THEN** symbol rows open the Option A rounded Symbol Picker modal (supporting `Default`/inherit, `None`/suppress `""`, curated picks, and custom input), color rows open the Visual Color Picker with `( × )` clear parity, and accepted edits commit as undoable mutations on `HistoryStack` while rendering live previews through `effective_preview_config`

#### Scenario: Preserving fast preset stepping and keyboard clear on Inspector symbol rows
- **WHEN** a user presses `h`/`l` or `Left`/`Right` on an `OptionGlyph` row with presets, or presses `Backspace`/`Delete` on a per-widget `Start Cap`, `End Cap`, or `Separator` row
- **THEN** `h`/`l`/`Left`/`Right` cycles presets without opening the modal, and `Backspace`/`Delete` clears the per-widget override back to `None` (inherit global) as an undoable edit

### Requirement: Inspector Option A row styling and Nerd Font Off parity for new cap rows
All new Property Inspector cap, separator, and cap-color rows SHALL render with split-edge form alignment (dimmed `·` leaders when unselected, flush-right controls, zero jitter), right-capped `DarkGray` selected bars with `lift_selected_row_contrast`, zero square-bracket chrome, and zero BMP PUA (`U+E000..=U+F8FF`) codepoints when Nerd Font is Off.

#### Scenario: Rendering new Inspector rows under Nerd Font On and Off
- **WHEN** the Property Inspector renders per-widget `Start Cap`, `End Cap`, `Separator`, `Start Cap Color`, and `End Cap Color` rows at `(160, 45)`, `(120, 35)`, `(80, 24)`, and `(40, 12)` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** unselected rows display dimmed `·` leaders with flush-right controls, selected rows apply `lift_selected_row_contrast` with a right cap when Nerd Font is On, zero square-bracket chrome appears, and `NerdFontMode::Off` emits zero `U+E000..=U+F8FF` codepoints

### Requirement: Borderless clean margin around Property Inspector widget preview
The Property Inspector SHALL frame its top widget live preview with a borderless clean margin—1 blank row above, 1 blank row below, and a 2-column horizontal inset on each side—on viewports with height `>= 10`, collapsing cleanly on shorter heights down to `40x12`, rendering against `effective_preview_config().globals`, and keeping all row hit rects aligned.

#### Scenario: Verifying padded Inspector preview across responsive sizes
- **WHEN** the Property Inspector renders a widget preview at `(160, 45)`, `(120, 35)`, `(80, 24)`, `(60, 20)`, `(40, 16)`, and `(40, 12)` under Nerd Font On and Off
- **THEN** viewports with Inspector inner height `>= 10` display a blank top row, a 2-column horizontally inset preview row using `effective_preview_config().globals`, and a blank bottom row; shorter heights collapse margins without overlap; and clicking any Inspector row or `( × )` clear pill hits the exact rendered row
