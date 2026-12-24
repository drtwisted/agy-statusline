## ADDED Requirements

### Requirement: Symbol Picker and per-widget cap/separator controls in Property Inspector
The Property Inspector SHALL open the shared Option A rounded Symbol Picker modal for every glyph/symbol row (`OptionGlyph` including `icon`, `custom_symbol`, `separator`, plus Common Styling per-widget `start_cap`, `end_cap`, and `separator` overrides) and expose per-widget `start_cap_fg` and `end_cap_fg` rows via the shared Visual Color Picker using split-edge form rows with dimmed `·` leaders and right-capped selected rows with `lift_selected_row_contrast`.

#### Scenario: Editing widget icon, caps, cap colors, and trailing separator via pickers
- **WHEN** a user inspects a widget and activates its `Icon`, `Start Cap`, `End Cap`, `Separator`, `Start Cap Color`, or `End Cap Color` row
- **THEN** symbol rows open the Symbol Picker modal (supporting `Default`/inherit, `None`/suppress `""`, curated picks, and custom input), color rows open the Visual Color Picker with `( × )` clear parity, and accepted edits commit as undoable mutations with live preview updates

### Requirement: Borderless clean margin around Property Inspector widget preview
The Property Inspector SHALL surround its top widget live preview with a 1-row top margin, 1-row bottom margin, and 2-column horizontal inset on standard viewports, collapsing gracefully on tight terminal heights (`< 10` rows down to `40x12`) without shifting row hit rects.

#### Scenario: Verifying padded Inspector preview across responsive sizes
- **WHEN** the Property Inspector renders a widget preview at `160x45`, `120x35`, `80x24`, and `40x12` under Nerd Font On and Off
- **THEN** standard heights display blank spacing above and below the horizontally inset preview, `40x12` compacts cleanly without overlap, and clicking any Inspector row below targets the exact rendered row
