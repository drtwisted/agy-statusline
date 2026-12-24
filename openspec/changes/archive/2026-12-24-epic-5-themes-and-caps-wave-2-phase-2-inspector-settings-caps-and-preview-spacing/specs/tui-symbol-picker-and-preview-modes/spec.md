# Spec Delta

## ADDED Requirements

### Requirement: Borderless clean margin around Property Inspector widget live preview
The Property Inspector SHALL frame the inspected widget's live preview with a borderless clean margin—1 blank row above, 1 blank row below, and a 2-column horizontal inset—separating the preview cleanly from the header label and the split-edge form rows below, while collapsing margins gracefully below 10 rows down to `40x12` and rendering against `effective_preview_config().globals`.

#### Scenario: Standard viewports show padded preview and tight viewports collapse cleanly
- **WHEN** the Property Inspector renders at `(160, 45)`, `(120, 35)`, `(80, 24)`, and `(40, 12)` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** standard viewports render a blank row above and below the horizontally inset preview (showing live staged Symbol Picker and Color Picker globals), tight viewports (`height < 10`) collapse spacing cleanly without overlapping form rows, and all Inspector row hit rects remain aligned
