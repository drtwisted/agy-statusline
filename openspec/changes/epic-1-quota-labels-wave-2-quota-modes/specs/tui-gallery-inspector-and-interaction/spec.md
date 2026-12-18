# Spec Delta

## ADDED Requirements

### Requirement: Property Inspector option description and notice footer
The Property Inspector SHALL reserve a compact dimmed hint/notice footer at the bottom of the Inspector pane when vertical space permits, displaying the selected option's `OptionDescriptor.description` (or contextual guidance for Common Styling and `quota` `window` selection behavior) so users see behavior notices directly inside the editor.

#### Scenario: Displaying option behavior notices when navigating Inspector controls
- **WHEN** the user inspects a `quota` widget in the Property Inspector and moves selection onto the `window` option row (including when `window` is set to `"any"`, `"5h"`, or `"weekly"`)
- **THEN** the Inspector footer renders a clear dimmed notice explaining that `"5h"`/`"weekly"` filter matching windows (hiding when absent in windowed payloads) and `"any"` selects the lowest-remaining bucket in the active family, and updates the Common Styling `label` default badge dynamically as `window` or `selection` changes
