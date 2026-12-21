# Spec Delta

## MODIFIED Requirements

### Requirement: Responsive viewport matrix across screens and modals
The end-to-end headless test suite SHALL render all workbench screens and modals across the canonical viewports (`160x45`, `120x35`, `80x24`, `60x20`, `40x12`, and `36x10`) asserting zero panics, non-overlapping layout rectangles for the 1-row `[1]` header and consolidated `[4] Live Preview` dock, readable content, minimum-size resize guard at `36x10`, and `80x24` overlay Inspector toggle/dismissal keeping `[1]` and `[4]` visible.

#### Scenario: All screens and modals render cleanly across all five breakpoints
- **WHEN** a headless test renders Status Line, Window Title, Themes (including kind filters and swatches), Host, Welcome, Settings, Import/Export, `F8` Corrupt Overwrite, Quit Guard, and Help views at `160x45`, `120x35`, `80x24`, `60x20`, `40x12`, and `36x10`
- **THEN** every frame renders without panics or overlapping chrome rects, `80x24` keeps `[1]` and `[4] Live Preview` visible while opening and dismissing the overlay Inspector, and `36x10` displays the minimum-size resize guard
